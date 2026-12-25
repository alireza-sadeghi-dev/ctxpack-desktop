use ctxpack::source::{ParsedPath, parse_path, parse_path_with_home};

#[test]
fn parses_wsl_unc_paths() {
    let cases = [
        (
            r"\\wsl.localhost\Ubuntu\home\u\proj",
            "Ubuntu",
            "/home/u/proj",
        ),
        (
            "//wsl.localhost/Ubuntu/home/u/proj",
            "Ubuntu",
            "/home/u/proj",
        ),
        (r"\\WSL$\Ubuntu\home\u\proj", "Ubuntu", "/home/u/proj"),
        (r"//WSL$/Ubuntu/home/u/proj", "Ubuntu", "/home/u/proj"),
        (
            r"\\?\UNC\wsl.localhost\Ubuntu\home\u\proj",
            "Ubuntu",
            "/home/u/proj",
        ),
        (r"\\?\UNC\wsl.localhost\Ubuntu", "Ubuntu", "/"),
        (
            r"\\wsl.localhost\Debian\mnt\c\work",
            "Debian",
            "/mnt/c/work",
        ),
    ];
    for (input, distro, path) in cases {
        assert_eq!(
            parse_path(input, None).unwrap(),
            ParsedPath::Wsl {
                distro: distro.to_string(),
                path: path.to_string()
            },
            "input {input}"
        );
    }
}

#[test]
fn parses_local_and_windows_linux_paths() {
    assert_eq!(
        parse_path(r"C:\Users\me\proj", None).unwrap(),
        ParsedPath::Local(r"C:\Users\me\proj".to_string())
    );
    assert_eq!(
        parse_path("/home/u/p", None).unwrap(),
        ParsedPath::Local("/home/u/p".to_string())
    );
    assert_eq!(
        parse_path("/home/u/p", Some("Ubuntu")).unwrap(),
        ParsedPath::Wsl {
            distro: "Ubuntu".to_string(),
            path: "/home/u/p".to_string()
        }
    );
    assert_eq!(
        parse_path(r"\\server\share\p", None).unwrap(),
        ParsedPath::Local(r"\\server\share\p".to_string())
    );
    let spaced = "/tmp/پروژه من/پوشه";
    assert_eq!(
        parse_path(spaced, None).unwrap(),
        ParsedPath::Local(spaced.to_string())
    );
    assert!(parse_path("  ", None).is_err());
}

#[test]
fn expands_tilde_with_home() {
    assert_eq!(
        parse_path_with_home("~/پروژه من", Some("Ubuntu"), Some("/home/u/")).unwrap(),
        ParsedPath::Wsl {
            distro: "Ubuntu".to_string(),
            path: "/home/u/پروژه من".to_string()
        }
    );
    assert_eq!(
        parse_path_with_home("~", Some("Ubuntu"), Some("/home/u")).unwrap(),
        ParsedPath::Wsl {
            distro: "Ubuntu".to_string(),
            path: "/home/u".to_string()
        }
    );
}
