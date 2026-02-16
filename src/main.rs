use std::env;
use std::fmt;
use std::process;
use std::str::FromStr;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use uuid::v1::Context;
use uuid::{Timestamp, Uuid};

const HELP_TEXT: &str = "Usage:
 uuidgen [options]

Create a new UUID value.

Options:
 -r, --random        generate random-based uuid
 -t, --time          generate time-based uuid
 -n, --namespace ns  generate hash-based uuid in this namespace
                       available namespaces: @dns @url @oid @x500
 -N, --name name     generate hash-based uuid from this name
 -m, --md5           generate md5 hash
 -s, --sha1          generate sha1 hash
 -x, --hex           interpret name as hex string
 -hdr                emit C header-style UUID bytes (macOS compatibility)

 -h, --help          display this help
 -V, --version       display version

For more details see uuidgen(1).";

static V1_CONTEXT: OnceLock<Mutex<Context>> = OnceLock::new();

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Random,
    Time,
    Md5,
    Sha1,
}

impl Default for Mode {
    fn default() -> Self {
        Self::Random
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Options {
    mode: Mode,
    namespace: Option<String>,
    name: Option<String>,
    hex_name: bool,
    hdr: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Action {
    Help,
    Version,
    Generate(Options),
}

#[derive(Debug)]
enum Error {
    Usage(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Usage(msg) => write!(f, "{msg}"),
        }
    }
}

fn main() {
    match run(env::args().collect()) {
        Ok(()) => process::exit(0),
        Err(Error::Usage(msg)) => {
            eprintln!("uuidgen: {msg}");
            eprintln!("Try 'uuidgen --help' for more information.");
            process::exit(1);
        }
    }
}

fn run(args: Vec<String>) -> Result<(), Error> {
    match parse_args(&args[1..])? {
        Action::Help => {
            println!("{HELP_TEXT}");
            Ok(())
        }
        Action::Version => {
            println!("uuidgen {version}", version = env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Action::Generate(opts) => {
            let uuid = generate_uuid(&opts)?;
            if opts.hdr {
                println!("{}", format_header_uuid(uuid));
            } else {
                println!("{uuid}");
            }
            Ok(())
        }
    }
}

fn parse_args(args: &[String]) -> Result<Action, Error> {
    let mut opts = Options::default();
    let mut i = 0;

    while i < args.len() {
        let arg = &args[i];

        if arg == "-hdr" {
            opts.hdr = true;
            i += 1;
            continue;
        }

        if !arg.starts_with('-') || arg == "-" {
            i += 1;
            continue;
        }

        if arg == "--" {
            break;
        }

        if let Some(without_prefix) = arg.strip_prefix("--") {
            let (raw_name, inline_value) = match without_prefix.split_once('=') {
                Some((name, value)) => (name, Some(value.to_string())),
                None => (without_prefix, None),
            };
            let name = resolve_long_option(raw_name)?;
            match name {
                "help" => return Ok(Action::Help),
                "version" => return Ok(Action::Version),
                "random" => opts.mode = Mode::Random,
                "time" => opts.mode = Mode::Time,
                "md5" => opts.mode = Mode::Md5,
                "sha1" => opts.mode = Mode::Sha1,
                "hex" => opts.hex_name = true,
                "namespace" => {
                    opts.namespace = Some(next_value(args, &mut i, inline_value, "--namespace")?);
                }
                "name" => {
                    opts.name = Some(next_value(args, &mut i, inline_value, "--name")?);
                }
                _ => {
                    return Err(Error::Usage(format!("unsupported option '--{name}'")));
                }
            }

            i += 1;
            continue;
        }

        let short = &arg[1..];
        if short.is_empty() {
            i += 1;
            continue;
        }

        let mut chars = short.char_indices().peekable();
        while let Some((_, ch)) = chars.next() {
            match ch {
                'h' => return Ok(Action::Help),
                'V' => return Ok(Action::Version),
                'r' => opts.mode = Mode::Random,
                't' => opts.mode = Mode::Time,
                'm' => opts.mode = Mode::Md5,
                's' => opts.mode = Mode::Sha1,
                'x' => opts.hex_name = true,
                'n' | 'N' => {
                    let remainder = chars
                        .peek()
                        .map(|(next_idx, _)| short[*next_idx..].to_string());
                    let option = if ch == 'n' { "-n" } else { "-N" };
                    let value = if let Some(rest) = remainder {
                        rest
                    } else {
                        i += 1;
                        args.get(i).cloned().ok_or_else(|| {
                            Error::Usage(format!("option '{option}' requires an argument"))
                        })?
                    };

                    if ch == 'n' {
                        opts.namespace = Some(value);
                    } else {
                        opts.name = Some(value);
                    }
                    break;
                }
                _ => {
                    return Err(Error::Usage(format!("invalid option -- '{ch}'")));
                }
            }
        }

        i += 1;
    }

    validate_options(&opts)?;
    Ok(Action::Generate(opts))
}

fn resolve_long_option(raw: &str) -> Result<&'static str, Error> {
    const LONG_OPTIONS: &[&str] = &[
        "random",
        "time",
        "namespace",
        "name",
        "md5",
        "sha1",
        "hex",
        "help",
        "version",
    ];

    let mut matches = LONG_OPTIONS
        .iter()
        .copied()
        .filter(|name| name.starts_with(raw));
    let first = matches
        .next()
        .ok_or_else(|| Error::Usage(format!("unrecognized option '--{raw}'")))?;

    if matches.next().is_some() {
        return Err(Error::Usage(format!("option '--{raw}' is ambiguous")));
    }

    Ok(first)
}

fn next_value(
    args: &[String],
    index: &mut usize,
    inline_value: Option<String>,
    option: &str,
) -> Result<String, Error> {
    if let Some(value) = inline_value {
        return Ok(value);
    }

    *index += 1;
    args.get(*index)
        .cloned()
        .ok_or_else(|| Error::Usage(format!("option '{option}' requires an argument")))
}

fn validate_options(opts: &Options) -> Result<(), Error> {
    match opts.mode {
        Mode::Md5 | Mode::Sha1 => {
            if opts.namespace.is_none() {
                if opts.name.is_some() {
                    return Err(Error::Usage(
                        "--name requires --namespace argument".to_string(),
                    ));
                }
                return Err(Error::Usage(
                    "--md5 or --sha1 requires --namespace argument".to_string(),
                ));
            }

            if opts.name.is_none() {
                return Err(Error::Usage(
                    "--namespace requires --name argument".to_string(),
                ));
            }
        }
        Mode::Random | Mode::Time => {
            if opts.namespace.is_some() {
                return Err(Error::Usage(
                    "--namespace requires --md5 or --sha1".to_string(),
                ));
            }
            if opts.name.is_some() {
                return Err(Error::Usage(
                    "--name requires --namespace argument".to_string(),
                ));
            }
        }
    }

    Ok(())
}

fn generate_uuid(opts: &Options) -> Result<Uuid, Error> {
    match opts.mode {
        Mode::Random => Ok(Uuid::new_v4()),
        Mode::Time => Ok(generate_time_uuid()),
        Mode::Md5 | Mode::Sha1 => {
            let namespace = parse_namespace(opts.namespace.as_deref().unwrap_or_default())?;
            let raw_name = opts.name.as_deref().unwrap_or_default();
            let name_bytes = if opts.hex_name {
                hex::decode(raw_name)
                    .map_err(|_| Error::Usage("not a valid hex string".to_string()))?
            } else {
                raw_name.as_bytes().to_vec()
            };

            Ok(match opts.mode {
                Mode::Md5 => Uuid::new_v3(&namespace, &name_bytes),
                Mode::Sha1 => Uuid::new_v5(&namespace, &name_bytes),
                Mode::Random | Mode::Time => unreachable!(),
            })
        }
    }
}

fn parse_namespace(raw: &str) -> Result<Uuid, Error> {
    match raw {
        "@dns" => Ok(Uuid::NAMESPACE_DNS),
        "@url" => Ok(Uuid::NAMESPACE_URL),
        "@oid" => Ok(Uuid::NAMESPACE_OID),
        "@x500" => Ok(Uuid::NAMESPACE_X500),
        other if other.starts_with('@') => {
            Err(Error::Usage(format!("unknown namespace alias: '{other}'")))
        }
        other => Uuid::from_str(other)
            .map_err(|_| Error::Usage(format!("invalid uuid for namespace: '{other}'"))),
    }
}

fn generate_time_uuid() -> Uuid {
    let context = V1_CONTEXT.get_or_init(|| {
        let seed = Uuid::new_v4();
        let seed_bytes = seed.as_bytes();
        let sequence_seed = u16::from_be_bytes([seed_bytes[0], seed_bytes[1]]);
        Mutex::new(Context::new(sequence_seed))
    });

    let mut node_id = [0u8; 6];
    node_id.copy_from_slice(&Uuid::new_v4().as_bytes()[..6]);
    node_id[0] |= 0x01;

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO);

    let ts = {
        let guard = context
            .lock()
            .expect("uuid v1 context mutex should not be poisoned");
        Timestamp::from_unix(&*guard, now.as_secs(), now.subsec_nanos())
    };

    Uuid::new_v1(ts, &node_id)
}

fn format_header_uuid(uuid: Uuid) -> String {
    let bytes = uuid.as_bytes();
    format!(
        "#define UUIDGEN_UUID_BYTES {{ {:#04x}, {:#04x}, {:#04x}, {:#04x}, {:#04x}, {:#04x}, {:#04x}, {:#04x}, {:#04x}, {:#04x}, {:#04x}, {:#04x}, {:#04x}, {:#04x}, {:#04x}, {:#04x} }}",
        bytes[0],
        bytes[1],
        bytes[2],
        bytes[3],
        bytes[4],
        bytes[5],
        bytes[6],
        bytes[7],
        bytes[8],
        bytes[9],
        bytes[10],
        bytes[11],
        bytes[12],
        bytes[13],
        bytes[14],
        bytes[15],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(parts: &[&str]) -> Vec<String> {
        parts.iter().map(|part| (*part).to_string()).collect()
    }

    #[test]
    fn help_short_circuits() {
        let action = parse_args(&strings(&["-hq"])).expect("parse should succeed");
        assert_eq!(action, Action::Help);
    }

    #[test]
    fn version_short_circuits() {
        let action = parse_args(&strings(&["-Vzzz"])).expect("parse should succeed");
        assert_eq!(action, Action::Version);
    }

    #[test]
    fn mode_flag_last_one_wins() {
        let action = parse_args(&strings(&["-r", "-t", "-r"])).expect("parse should succeed");
        let Action::Generate(opts) = action else {
            panic!("expected generate action");
        };

        assert_eq!(opts.mode, Mode::Random);
    }

    #[test]
    fn md5_hash_requires_namespace() {
        let err = parse_args(&strings(&["-m"])).expect_err("parse should fail");
        assert_eq!(
            err.to_string(),
            "--md5 or --sha1 requires --namespace argument"
        );
    }

    #[test]
    fn name_requires_namespace_for_hash_mode() {
        let err = parse_args(&strings(&["-m", "-N", "foo"])).expect_err("parse should fail");
        assert_eq!(err.to_string(), "--name requires --namespace argument");
    }

    #[test]
    fn namespace_requires_hash_mode() {
        let err =
            parse_args(&strings(&["-n", "@dns", "-N", "foo"])).expect_err("parse should fail");
        assert_eq!(err.to_string(), "--namespace requires --md5 or --sha1");
    }

    #[test]
    fn parse_attached_short_values() {
        let action =
            parse_args(&strings(&["-n@dns", "-Nfoo", "-s"])).expect("parse should succeed");
        let Action::Generate(opts) = action else {
            panic!("expected generate action");
        };

        assert_eq!(opts.mode, Mode::Sha1);
        assert_eq!(opts.namespace.as_deref(), Some("@dns"));
        assert_eq!(opts.name.as_deref(), Some("foo"));
    }

    #[test]
    fn parse_long_abbreviations() {
        let action = parse_args(&strings(&["--ra"])).expect("parse should succeed");
        let Action::Generate(opts) = action else {
            panic!("expected generate action");
        };

        assert_eq!(opts.mode, Mode::Random);
    }

    #[test]
    fn parse_ambiguous_long_option() {
        let err = parse_args(&strings(&["--na"])).expect_err("parse should fail");
        assert_eq!(err.to_string(), "option '--na' is ambiguous");
    }

    #[test]
    fn parse_namespace_aliases() {
        assert_eq!(
            parse_namespace("@dns").expect("dns namespace"),
            Uuid::NAMESPACE_DNS
        );
        assert_eq!(
            parse_namespace("@url").expect("url namespace"),
            Uuid::NAMESPACE_URL
        );
        assert_eq!(
            parse_namespace("@oid").expect("oid namespace"),
            Uuid::NAMESPACE_OID
        );
        assert_eq!(
            parse_namespace("@x500").expect("x500 namespace"),
            Uuid::NAMESPACE_X500
        );
    }

    #[test]
    fn parse_namespace_errors() {
        let alias_error = parse_namespace("@DNS").expect_err("alias should fail");
        assert_eq!(alias_error.to_string(), "unknown namespace alias: '@DNS'");

        let uuid_error = parse_namespace("blah").expect_err("uuid should fail");
        assert_eq!(uuid_error.to_string(), "invalid uuid for namespace: 'blah'");
    }

    #[test]
    fn hash_generation_matches_known_vectors() {
        let md5 = generate_uuid(&Options {
            mode: Mode::Md5,
            namespace: Some("@dns".to_string()),
            name: Some("foo".to_string()),
            hex_name: false,
            hdr: false,
        })
        .expect("md5 generation should succeed");
        assert_eq!(md5.to_string(), "3f46ae03-c654-36b0-a55d-cd0aa042c9f2");

        let sha1 = generate_uuid(&Options {
            mode: Mode::Sha1,
            namespace: Some("@dns".to_string()),
            name: Some("foo".to_string()),
            hex_name: false,
            hdr: false,
        })
        .expect("sha1 generation should succeed");
        assert_eq!(sha1.to_string(), "b84ed8ed-a7b1-502f-83f6-90132e68adef");
    }

    #[test]
    fn hex_name_mode_is_supported() {
        let md5 = generate_uuid(&Options {
            mode: Mode::Md5,
            namespace: Some("@dns".to_string()),
            name: Some("666f6f".to_string()),
            hex_name: true,
            hdr: false,
        })
        .expect("md5 generation should succeed");

        assert_eq!(md5.to_string(), "3f46ae03-c654-36b0-a55d-cd0aa042c9f2");
    }

    #[test]
    fn invalid_hex_name_is_rejected() {
        let err = generate_uuid(&Options {
            mode: Mode::Sha1,
            namespace: Some("@dns".to_string()),
            name: Some("zzz".to_string()),
            hex_name: true,
            hdr: false,
        })
        .expect_err("hex decode should fail");

        assert_eq!(err.to_string(), "not a valid hex string");
    }

    #[test]
    fn header_output_uses_c_initializer_format() {
        let sample = Uuid::from_str("00112233-4455-6677-8899-aabbccddeeff").expect("sample uuid");
        let header = format_header_uuid(sample);
        assert_eq!(
            header,
            "#define UUIDGEN_UUID_BYTES { 0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xff }"
        );
    }
}
