//! The sandbox launcher on its own, for tests of the sandbox (the real binary does this as `anybot __anybot_sandbox`, which drops the first two arguments the same way).

fn main() {
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(2).collect();
    anybot_agent::sandbox_launch(&args)
}
