//! Turn command inputs into catalog items.
//!
//! Paths and executables are not checked for existence here.

use std::collections::HashSet;

use crate::{
    Action, ActionKind, Catalog, CommandInput, Item, ValidateError, PRIMARY_ACTION_ID,
    SUPPORTED_SCHEMA_VERSION,
};

/// Validate `commands` and build a catalog.
///
/// `schema_version` must be [`SUPPORTED_SCHEMA_VERSION`]. Duplicate ids, empty
/// ids, empty names, unknown kinds, empty programs, empty directory targets,
/// empty working directories, and URLs that are not absolute `http` or `https`
/// URLs with a host are rejected.
pub fn catalog_from_commands(
    schema_version: u32,
    commands: &[CommandInput],
) -> Result<Catalog, ValidateError> {
    if schema_version != SUPPORTED_SCHEMA_VERSION {
        return Err(ValidateError::UnsupportedSchema {
            found: schema_version,
        });
    }

    let mut seen = HashSet::with_capacity(commands.len());
    let mut items = Vec::with_capacity(commands.len());
    for command in commands {
        if command.id.is_empty() {
            return Err(ValidateError::EmptyId);
        }
        if !seen.insert(command.id.as_str()) {
            return Err(ValidateError::DuplicateId {
                id: command.id.clone(),
            });
        }
        items.push(item_from_command(command)?);
    }

    Ok(Catalog {
        schema_version,
        items,
    })
}

fn item_from_command(command: &CommandInput) -> Result<Item, ValidateError> {
    if command.name.is_empty() {
        return Err(ValidateError::EmptyName {
            id: command.id.clone(),
        });
    }

    let kind = action_kind(command)?;
    let subtitle = match &kind {
        ActionKind::Process { program, .. } => program.clone(),
        ActionKind::Url { target } => target.clone(),
        ActionKind::Directory { path } => path.clone(),
    };

    Ok(Item {
        id: command.id.clone(),
        title: command.name.clone(),
        subtitle,
        source_id: "config".to_string(),
        tags: command.keywords.clone(),
        actions: vec![Action {
            id: PRIMARY_ACTION_ID.to_string(),
            label: "Open".to_string(),
            kind,
        }],
    })
}

fn action_kind(command: &CommandInput) -> Result<ActionKind, ValidateError> {
    match command.kind.as_str() {
        "process" => process_kind(command),
        "url" => url_kind(command),
        "directory" => directory_kind(command),
        other => Err(ValidateError::UnknownKind {
            id: command.id.clone(),
            kind: other.to_string(),
        }),
    }
}

fn process_kind(command: &CommandInput) -> Result<ActionKind, ValidateError> {
    let program = match command.program.as_deref() {
        Some(program) if !program.is_empty() => program.to_string(),
        _ => {
            return Err(ValidateError::EmptyProgram {
                id: command.id.clone(),
            })
        }
    };
    if matches!(command.working_directory.as_deref(), Some("")) {
        return Err(ValidateError::EmptyWorkingDirectory {
            id: command.id.clone(),
        });
    }
    Ok(ActionKind::Process {
        program,
        args: command.args.clone(),
        working_directory: command.working_directory.clone(),
    })
}

fn url_kind(command: &CommandInput) -> Result<ActionKind, ValidateError> {
    match command.target.as_deref() {
        Some(target) if is_absolute_http_url(target) => Ok(ActionKind::Url {
            target: target.to_string(),
        }),
        Some(target) => Err(ValidateError::InvalidUrl {
            id: command.id.clone(),
            target: target.to_string(),
        }),
        None => Err(ValidateError::InvalidUrl {
            id: command.id.clone(),
            target: String::new(),
        }),
    }
}

fn directory_kind(command: &CommandInput) -> Result<ActionKind, ValidateError> {
    match command.target.as_deref() {
        Some(path) if !path.is_empty() => Ok(ActionKind::Directory {
            path: path.to_string(),
        }),
        _ => Err(ValidateError::EmptyDirectory {
            id: command.id.clone(),
        }),
    }
}

/// Absolute `http` or `https` URL with a non-empty host.
///
/// Scheme comparison is ASCII case-insensitive. The string is not fetched and
/// the host is not resolved.
fn is_absolute_http_url(target: &str) -> bool {
    if target.is_empty() || contains_forbidden(target) {
        return false;
    }
    let after_scheme = if let Some(rest) = strip_scheme(target, "https") {
        rest
    } else if let Some(rest) = strip_scheme(target, "http") {
        rest
    } else {
        return false;
    };
    let Some(after_slashes) = after_scheme.strip_prefix("//") else {
        return false;
    };
    if after_slashes.is_empty() {
        return false;
    }
    let authority_len = after_slashes
        .find(['/', '?', '#'])
        .unwrap_or(after_slashes.len());
    let authority = &after_slashes[..authority_len];
    let tail = &after_slashes[authority_len..];
    authority_has_host(authority) && tail_ok(tail)
}

fn contains_forbidden(target: &str) -> bool {
    target.chars().any(|c| {
        c.is_whitespace()
            || c.is_control()
            || matches!(c, '\\' | '<' | '>' | '"' | '`' | '{' | '}' | '|' | '^')
    })
}

fn strip_scheme<'a>(target: &'a str, scheme: &str) -> Option<&'a str> {
    let bytes = target.as_bytes();
    let scheme = scheme.as_bytes();
    if bytes.len() <= scheme.len() || !bytes[..scheme.len()].eq_ignore_ascii_case(scheme) {
        return None;
    }
    if bytes[scheme.len()] != b':' {
        return None;
    }
    Some(&target[scheme.len() + 1..])
}

fn authority_has_host(authority: &str) -> bool {
    if authority.is_empty() {
        return false;
    }
    let hostport = if let Some(at) = authority.rfind('@') {
        let userinfo = &authority[..at];
        if userinfo.is_empty() || !userinfo.chars().all(is_userinfo_char) {
            return false;
        }
        &authority[at + 1..]
    } else {
        authority
    };
    if hostport.is_empty() {
        return false;
    }
    if let Some(inside) = hostport.strip_prefix('[') {
        let Some(end) = inside.find(']') else {
            return false;
        };
        let ipv6 = &inside[..end];
        let after = &inside[end + 1..];
        return is_ipv6(ipv6) && (after.is_empty() || port_suffix_ok(after));
    }
    match hostport.split_once(':') {
        Some((host, port)) => is_reg_name(host) && is_port(port),
        None => is_reg_name(hostport),
    }
}

fn is_ipv6(host: &str) -> bool {
    if host.is_empty() || !host.contains(':') {
        return false;
    }
    host.chars()
        .all(|c| c.is_ascii_hexdigit() || c == ':' || c == '.')
}

fn port_suffix_ok(suffix: &str) -> bool {
    suffix.strip_prefix(':').is_some_and(is_port)
}

fn is_port(port: &str) -> bool {
    if port.is_empty() || port.len() > 5 || !port.bytes().all(|byte| byte.is_ascii_digit()) {
        return false;
    }
    port.parse::<u16>().is_ok()
}

fn is_reg_name(host: &str) -> bool {
    !host.is_empty() && host.chars().all(is_reg_name_char)
}

fn is_reg_name_char(c: char) -> bool {
    c.is_ascii_alphanumeric()
        || matches!(c, '-' | '.' | '_' | '~' | '%')
        || (!c.is_ascii() && !c.is_control() && !c.is_whitespace())
}

fn is_userinfo_char(c: char) -> bool {
    c.is_ascii_alphanumeric()
        || matches!(
            c,
            '-' | '.'
                | '_'
                | '~'
                | '%'
                | '!'
                | '$'
                | '&'
                | '\''
                | '('
                | ')'
                | '*'
                | '+'
                | ','
                | ';'
                | '='
                | ':'
        )
}

fn tail_ok(tail: &str) -> bool {
    if tail.is_empty() {
        return true;
    }
    matches!(tail.chars().next(), Some('/' | '?' | '#'))
        && tail.chars().filter(|c| *c == '#').count() <= 1
}
