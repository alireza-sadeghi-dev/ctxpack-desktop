use std::cmp::Ordering;

#[cfg(windows)]
mod platform {
    use std::cmp::Ordering;

    #[link(name = "shlwapi")]
    unsafe extern "system" {
        fn StrCmpLogicalW(psz1: *const u16, psz2: *const u16) -> i32;
    }

    pub(super) fn compare(a: &str, b: &str) -> Ordering {
        let a: Vec<u16> = a.encode_utf16().chain(std::iter::once(0)).collect();
        let b: Vec<u16> = b.encode_utf16().chain(std::iter::once(0)).collect();
        let result = unsafe { StrCmpLogicalW(a.as_ptr(), b.as_ptr()) };
        result.cmp(&0)
    }
}

#[cfg(not(windows))]
mod platform {
    use std::cmp::Ordering;

    fn class(c: char) -> u8 {
        if c.is_ascii_digit() {
            1
        } else if c.is_alphabetic() {
            2
        } else {
            0
        }
    }

    fn trim_zeros(run: &[char]) -> &[char] {
        let start = run
            .iter()
            .position(|c| *c != '0')
            .unwrap_or(run.len().saturating_sub(1));
        &run[start..]
    }

    pub(super) fn compare(a: &str, b: &str) -> Ordering {
        let a: Vec<char> = a.chars().flat_map(char::to_lowercase).collect();
        let b: Vec<char> = b.chars().flat_map(char::to_lowercase).collect();
        let mut i = 0usize;
        let mut j = 0usize;
        while i < a.len() && j < b.len() {
            let ca = a[i];
            let cb = b[j];
            let ra = class(ca);
            let rb = class(cb);
            if ra != rb {
                return ra.cmp(&rb);
            }
            if ra == 1 {
                let a_start = i;
                while i < a.len() && a[i].is_ascii_digit() {
                    i += 1;
                }
                let b_start = j;
                while j < b.len() && b[j].is_ascii_digit() {
                    j += 1;
                }
                let a_run = &a[a_start..i];
                let b_run = &b[b_start..j];
                let a_trim = trim_zeros(a_run);
                let b_trim = trim_zeros(b_run);
                let ord = a_trim
                    .len()
                    .cmp(&b_trim.len())
                    .then_with(|| a_trim.cmp(b_trim));
                if ord != Ordering::Equal {
                    return ord;
                }
                let zeros = (a_run.len() - a_trim.len()).cmp(&(b_run.len() - b_trim.len()));
                if zeros != Ordering::Equal {
                    return zeros;
                }
                continue;
            }
            if ca != cb {
                return ca.cmp(&cb);
            }
            i += 1;
            j += 1;
        }
        (a.len() - i).cmp(&(b.len() - j))
    }
}

pub fn compare_names(a: &str, b: &str) -> Ordering {
    platform::compare(a, b)
}

pub fn compare_paths(a: &str, b: &str) -> Ordering {
    let a_parts: Vec<&str> = a.split('/').filter(|part| !part.is_empty()).collect();
    let b_parts: Vec<&str> = b.split('/').filter(|part| !part.is_empty()).collect();
    for (index, (a_part, b_part)) in a_parts.iter().zip(&b_parts).enumerate() {
        let a_is_dir = index + 1 < a_parts.len();
        let b_is_dir = index + 1 < b_parts.len();
        if a_is_dir != b_is_dir {
            return if a_is_dir {
                Ordering::Less
            } else {
                Ordering::Greater
            };
        }
        let ord = compare_names(a_part, b_part);
        if ord != Ordering::Equal {
            return ord;
        }
    }
    a_parts.len().cmp(&b_parts.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_names_naturally_and_case_insensitively() {
        assert_eq!(compare_names("file2", "file10"), Ordering::Less);
        assert_eq!(compare_names("File2", "file10"), Ordering::Less);
        assert_eq!(compare_names("alpha", "Beta"), Ordering::Less);
        assert_eq!(compare_names("same", "SAME"), Ordering::Equal);
    }

    #[cfg(not(windows))]
    #[test]
    fn punctuation_digits_letters_order() {
        assert_eq!(compare_names(".env", "0.txt"), Ordering::Less);
        assert_eq!(compare_names("0.txt", "a.txt"), Ordering::Less);
        assert_eq!(compare_names("_x", "0"), Ordering::Less);
    }

    #[test]
    fn compares_paths_folders_first_and_naturally() {
        let mut paths = vec![
            "README.md",
            "file10.txt",
            "file2.txt",
            "src/main.rs",
            "src/lib.rs",
            "docs/nested/a.txt",
        ];
        paths.sort_by(|a, b| compare_paths(a, b));
        assert_eq!(
            paths,
            vec![
                "docs/nested/a.txt",
                "src/lib.rs",
                "src/main.rs",
                "file2.txt",
                "file10.txt",
                "README.md",
            ]
        );
    }
}
