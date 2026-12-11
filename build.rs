// Links SDL2. On the TV: our SDL-webOS build (make sdl -> build/sdl/lib), found at run time in the
// package's lib/ through DT_RPATH. RPATH, not RUNPATH: the app's jail sets LD_LIBRARY_PATH to /usr/lib
// first, which RUNPATH would lose to (LG's own SDL would load instead). On the desktop: pkg-config.
fn main() {
    println!("cargo:rerun-if-env-changed=SDL_LIB");
    let target = std::env::var("TARGET").unwrap_or_default();
    if target.starts_with("armv7") {
        let lib = std::env::var("SDL_LIB").unwrap_or_else(|_| "build/sdl/lib".into());
        println!("cargo:rustc-link-search=native={lib}");
        println!("cargo:rustc-link-lib=dylib=SDL2");
        println!("cargo:rustc-link-arg=-Wl,-rpath-link,{lib}");
        println!("cargo:rustc-link-arg=-Wl,--disable-new-dtags,-rpath,$ORIGIN/lib");
        return;
    }
    let out = std::process::Command::new("pkg-config").args(["--libs", "sdl2"]).output().expect("pkg-config sdl2");
    for flag in String::from_utf8_lossy(&out.stdout).split_whitespace() {
        if let Some(dir) = flag.strip_prefix("-L") {
            println!("cargo:rustc-link-search=native={dir}");
        } else if let Some(name) = flag.strip_prefix("-l") {
            if name != "SDL2main" {
                println!("cargo:rustc-link-lib=dylib={name}");
            }
        }
    }
}
