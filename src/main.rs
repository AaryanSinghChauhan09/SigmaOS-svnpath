#![forbid(unsafe_code)]

fn main() {
    let prog = std::env::args_os()
        .next()
        .unwrap_or_else(|| "svnpath".into());
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    std::process::exit(sigmaos_svnpath::run(&args, &prog));
}
