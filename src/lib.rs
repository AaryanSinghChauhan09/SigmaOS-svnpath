#![forbid(unsafe_code)]
//! `svnpath` — output svn url with support for tags and branches.
//!
//! Faithful Rust port of the devscripts `svnpath.pl` script:
//!
//! - `svn info . 2>/dev/null | grep -i ^URL: | cut -d' ' -f2`
//!   (Perl backticks keep the trailing newline; `$url` therefore ends
//!   with `\n`), falling back to
//!   `svk info . | grep -i '^Depot Path:' | cut -d' ' -f3`.
//! - Optional second argument is `chdir`'d into first; failure dies
//!   with `<path>: unreadable` and the chdir errno as exit status.
//! - With a non-empty first argument, the first `/trunk`, `/branches`,
//!   or `/tags` path component (followed by end-of-string, `/`, or the
//!   final newline matched by Perl's `$`) is replaced, then a
//!   `~/.svnpath` Perl override file is `require`d when present.

use std::env;
use std::ffi::{OsStr, OsString};
use std::io::{self, Write};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::{Command, Stdio};

/// `File::HomeDir->my_home`: `$ENV{HOME}` when defined (even empty),
/// else the passwd database home directory.
fn my_home() -> Vec<u8> {
    if let Some(h) = env::var_os("HOME") {
        return h.as_bytes().to_vec();
    }
    xgetpwuid_home()
}

/// Resolve the current user's home directory from `/etc/passwd` without unsafe FFI.
fn xgetpwuid_home() -> Vec<u8> {
    use std::os::unix::fs::MetadataExt;
    let Ok(meta) = std::fs::metadata("/proc/self") else {
        return Vec::new();
    };
    let uid_str = meta.uid().to_string();
    let Ok(passwd) = std::fs::read("/etc/passwd") else {
        return Vec::new();
    };
    for line in passwd.split(|&b| b == b'\n') {
        if line.is_empty() || line.starts_with(b"#") {
            continue;
        }
        let mut fields = line.split(|&b| b == b':');
        let _user = fields.next();
        let _pass = fields.next();
        let uid = fields.next();
        let _gid = fields.next();
        let _gecos = fields.next();
        let home = fields.next();
        if uid == Some(uid_str.as_bytes()) {
            if let Some(dir) = home {
                return dir.to_vec();
            }
        }
    }
    Vec::new()
}

/// Run a command the way Perl backticks do: via `/bin/sh -c`,
/// capturing stdout. `stderr_null` models the reference's
/// `2>/dev/null` on the `svn` call only.
fn backtick(cmd: &str, stderr_null: bool) -> Vec<u8> {
    // Perl backticks exec the shell as "sh" — dash reports errors
    // with that argv[0] ("sh: 1: svk: not found").
    let mut c = Command::new("sh");
    c.arg("-c")
        .arg(cmd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped());
    if stderr_null {
        c.stderr(Stdio::null());
    } else {
        c.stderr(Stdio::inherit());
    }
    match c.output() {
        Ok(o) => o.stdout,
        Err(_) => Vec::new(),
    }
}

/// Emulate `grep -i '^PREFIX:' | cut -d' ' -fFIELD` on captured bytes.
///
/// - grep keeps lines starting with `prefix:` case-insensitively.
/// - cut splits each kept line on single spaces (empty fields count);
///   lines containing no space are passed through unchanged (GNU cut
///   default without `-s`); a missing field yields an empty line.
fn cut_field(out: &[u8], prefix: &str, field: usize) -> Vec<u8> {
    let mut res = Vec::new();
    let pfx = prefix.as_bytes();
    for line in out.split(|&b| b == b'\n') {
        if line.len() <= pfx.len()
            || !line[..pfx.len()].eq_ignore_ascii_case(pfx)
            || line[pfx.len()] != b':'
        {
            continue;
        }
        if line.contains(&b' ') {
            // cut -fN: Nth single-space-separated field (empties count);
            // a missing field yields an empty line.
            let fields: Vec<&[u8]> = line.split(|&b| b == b' ').collect();
            if let Some(f) = fields.get(field - 1) {
                res.extend_from_slice(f);
            }
            res.push(b'\n');
        } else {
            // No delimiter: cut passes the whole line through.
            res.extend_from_slice(line);
            res.push(b'\n');
        }
    }
    res
}

/// `svn info . 2>/dev/null|grep -i ^URL: | cut -d' ' -f 2`, else the
/// `svk info .|grep -i '^Depot Path:' | cut -d' ' -f 3` fallback.
fn get_url() -> Vec<u8> {
    let out = backtick("svn info . 2>/dev/null", true);
    let url = cut_field(&out, "URL", 2);
    if !url.is_empty() {
        return url;
    }
    let out = backtick("svk info .", false);
    cut_field(&out, "Depot Path", 3)
}

/// Perl `s!/(?:trunk|branches|tags)($|/)!/$wanted$1!` — first match only.
/// `$` matches at end of string or before a single trailing newline;
/// when `$1` is `/` the matched slash is consumed and re-emitted.
fn substitute(url: &[u8], wanted: &[u8]) -> Vec<u8> {
    const WORDS: [&[u8]; 3] = [b"/trunk", b"/branches", b"/tags"];
    let n = url.len();
    for i in 0..n {
        for w in WORDS {
            if !url[i..].starts_with(w) {
                continue;
            }
            let after = i + w.len();
            let slash = after < n && url[after] == b'/';
            let dollar = after == n || (after == n - 1 && url[n - 1] == b'\n');
            if !(slash || dollar) {
                continue;
            }
            let mut out = Vec::with_capacity(n + wanted.len() + 1);
            out.extend_from_slice(&url[..i]);
            out.push(b'/');
            out.extend_from_slice(wanted);
            if slash {
                out.push(b'/');
            }
            out.extend_from_slice(&url[if slash { after + 1 } else { after }..]);
            return out;
        }
    }
    url.to_vec()
}

/// Outcome of the `~/.svnpath` `require` step.
enum Override {
    /// No `~/.svnpath` file exists.
    Absent,
    /// File existed and `require` succeeded; carries the url the
    /// wrapper printed (the possibly-mutated `$url`).
    Url(Vec<u8>),
    /// `require`/perl failed; carries the process exit code.
    Failed(i32),
}

/// `require ~/.svnpath` via a perl one-liner: the required file sees
/// and mutates `$main::url` exactly as in the reference. The wrapper
/// prints the (possibly modified) url on success.
///
/// Callsite diagnostics from `require` would say `at -e line 1.`;
/// they are rewritten to the reference's `at $0 line N.` form —
/// `Can't locate` failures attribute to the `require` line (86),
/// other callsite failures to the enclosing `if` line (85).
fn svnpath_override(url: &[u8], home: &[u8], prog: &OsStr) -> Override {
    let mut file = home.to_vec();
    file.extend_from_slice(b"/.svnpath");
    if !Path::new(OsStr::from_bytes(&file)).exists() {
        return Override::Absent;
    }
    let prog_str = "our $url = shift @ARGV; our $f = shift @ARGV; require $f; print $url";
    match Command::new("perl")
        .arg("-e")
        .arg(prog_str)
        .arg(OsStr::from_bytes(url))
        .arg(OsStr::from_bytes(&file))
        .stdin(Stdio::null())
        .output()
    {
        Ok(o) if o.status.success() => Override::Url(o.stdout),
        Ok(o) => {
            let _ = io::stderr()
                .lock()
                .write_all(&rewrite_callsite(&o.stderr, prog));
            Override::Failed(o.status.code().unwrap_or(1))
        }
        Err(_) => Override::Failed(1),
    }
}

/// Replace `at -e line N.` callsite markers in perl's stderr with the
/// reference script's `$0` and the observed line attribution.
fn rewrite_callsite(stderr: &[u8], prog: &OsStr) -> Vec<u8> {
    let marker = b"at -e line ";
    let mut out = Vec::with_capacity(stderr.len() + 32);
    let mut rest = stderr;
    while let Some(pos) = find_subslice(rest, marker) {
        out.extend_from_slice(&rest[..pos]);
        let after = &rest[pos + marker.len()..];
        // Perl line numbers are decimal; the marker ends with ".\n".
        let digits = after.iter().take_while(|b| b.is_ascii_digit()).count();
        let line_end = pos + marker.len() + digits;
        if digits == 0 || rest.get(line_end) != Some(&b'.') {
            // Not a real marker — emit literally and continue.
            out.extend_from_slice(marker);
            rest = after;
            continue;
        }
        // Choose the reference line by diagnostic content seen so far
        // in this message (back to the previous newline).
        let msg_start = out
            .iter()
            .rposition(|&b| b == b'\n')
            .map(|i| i + 1)
            .unwrap_or(0);
        let repline = if out[msg_start..].windows(12).any(|w| w == b"Can't locate") {
            86
        } else {
            85
        };
        out.extend_from_slice(b"at ");
        out.extend_from_slice(prog.as_bytes());
        out.extend_from_slice(format!(" line {}.", repline).as_bytes());
        rest = &rest[line_end + 1..];
    }
    out.extend_from_slice(rest);
    out
}

fn find_subslice(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// Run svnpath; `prog` is argv[0] verbatim bytes (Perl `$0` appears
/// in the `cannot get url` diagnostic).
pub fn run(args: &[OsString], prog: &OsStr) -> i32 {
    let wanted = args.first().map(|s| s.as_bytes()).unwrap_or(b"");
    let path = args.get(1).map(|s| s.as_bytes()).unwrap_or(b"");

    // `if (length $path) { chdir $path || die "$path: unreadable\n" }`
    if !path.is_empty() {
        if let Err(e) = env::set_current_dir(OsStr::from_bytes(path)) {
            let mut err = io::stderr().lock();
            let _ = err.write_all(path);
            let _ = err.write_all(b": unreadable\n");
            return e.raw_os_error().unwrap_or(255);
        }
    }

    let mut url = get_url();

    if url.is_empty() {
        // `die "cannot get url"` — appends " at $0 line 77."
        let mut err = io::stderr().lock();
        let _ = err.write_all(b"cannot get url at ");
        let _ = err.write_all(prog.as_bytes());
        let _ = err.write_all(b" line 77.\n");
        return 255;
    }

    if !wanted.is_empty() {
        url = substitute(&url, wanted);
        match svnpath_override(&url, &my_home(), prog) {
            Override::Absent => {}
            Override::Url(o) => url = o,
            Override::Failed(c) => return c,
        }
    }

    let mut out = io::stdout().lock();
    let _ = out.write_all(&url);
    0
}
