use std::{env, fs, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=app_icon.png");
    let target = env::var("TARGET").unwrap();
    if !target.contains("windows") {
        return;
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let png = include_bytes!("app_icon.png");
    let dimension = |bytes: &[u8]| {
        let pixels = u32::from_be_bytes(bytes.try_into().unwrap());
        assert!(
            (1..=256).contains(&pixels),
            "Windows icon must be 1 to 256 pixels per side"
        );
        if pixels == 256 {
            0
        } else {
            pixels as u8
        }
    };
    let mut ico = vec![
        0,
        0,
        1,
        0,
        1,
        0,
        dimension(&png[16..20]),
        dimension(&png[20..24]),
        0,
        0,
        1,
        0,
        32,
        0,
    ];
    ico.extend((png.len() as u32).to_le_bytes());
    ico.extend(22u32.to_le_bytes());
    ico.extend(png);
    fs::write(out.join("app.ico"), ico).unwrap();
    fs::write(out.join("app.rc"), "1 ICON \"app.ico\"\n").unwrap();
    let msvc = target.ends_with("msvc");
    let file = if msvc { "app.res" } else { "app.o" };
    let mut cmd = Command::new(if msvc { "rc.exe" } else { "windres" });
    if msvc {
        cmd.args(["/fo", file, "app.rc"]);
    } else {
        cmd.args(["-i", "app.rc", "-O", "coff", "-o", file]);
    }
    match cmd.current_dir(&out).status() {
        Ok(status) if status.success() => println!(
            "cargo:rustc-link-arg-bin=OpenFLOSIM={}",
            out.join(file).display()
        ),
        _ => {
            println!("cargo:warning=Resource compiler unavailable. Only runtime icon will be used.")
        }
    }
}
