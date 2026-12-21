//! Generate the Windows icon from the same geometry used in the app.
#[path = "src/brand.rs"]
mod brand;
use std::{env, fs, path::PathBuf, process::Command};

fn icon() -> Vec<u8> {
    let sizes = [16u32, 32, 48, 64];
    let mut data = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut offset = 6 + 16 * sizes.len() as u32;
    let mut dib = Vec::new();
    for n in sizes {
        let mask = n.div_ceil(32) * 4 * n;
        let length = 40 + n * n * 4 + mask;
        data.extend([n as u8, n as u8, 0, 0, 1, 0, 32, 0]);
        data.extend(length.to_le_bytes());
        data.extend(offset.to_le_bytes());
        offset += length;
        for value in [40, n, 2 * n, 0x0020_0001, 0, n * n * 4, 0, 0, 0, 0] {
            dib.extend(value.to_le_bytes());
        }
        let scale = 64. / n as f32;
        for y in (0..n).rev() {
            for x in 0..n {
                let [r, g, b, a] = brand::pixel(
                    (x as f32 + 0.5) * scale - 0.5,
                    (y as f32 + 0.5) * scale - 0.5,
                );
                dib.extend([b, g, r, a]);
            }
        }
        dib.resize(dib.len() + mask as usize, 0);
    }
    data.extend(dib);
    data
}

fn main() {
    // This resource script is self-contained and needs no C preprocessor.
    if env::args_os().any(|arg| arg == "rhub.rc") {
        print!("{}", include_str!("rhub.rc"));
        return;
    }
    println!("cargo:rerun-if-changed=src/brand.rs");
    println!("cargo:rerun-if-changed=rhub.rc");
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(out.join("rhub.ico"), icon()).unwrap();
    fs::write(out.join("rhub.rc"), include_bytes!("rhub.rc")).unwrap();
    let msvc = env::var("CARGO_CFG_TARGET_ENV").unwrap() == "msvc";
    let name = if msvc { "rhub.res" } else { "rhub.o" };
    let mut cmd = if msvc {
        let mut rc = Command::new("rc.exe");
        rc.args(["/nologo", "/forhub.res", "rhub.rc"]);
        rc
    } else {
        let mut windres = Command::new("windres");
        windres
            .arg(format!(
                "--preprocessor=\"{}\"",
                env::current_exe().unwrap().display()
            ))
            .args(["-i", "rhub.rc", "-O", "coff", "-o", name]);
        windres
    };
    match cmd.current_dir(&out).status() {
        Ok(status) if status.success() => {
            println!("cargo:rustc-link-arg={}", out.join(name).display())
        }
        _ => {
            println!("cargo:warning=Windows resource compiler unavailable. Explorer icon omitted.")
        }
    }
}
