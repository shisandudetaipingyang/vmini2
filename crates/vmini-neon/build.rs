use std::env;
use std::path::PathBuf;
use std::process::Command;

fn run(mut command: Command) {
    let status = command.status().expect("failed to execute tool");
    assert!(status.success(), "tool exited with {status}");
}

fn main() {
    println!("cargo:rerun-if-changed=csrc/blue_noise_lut.c");
    println!("cargo:rerun-if-changed=csrc/vda_neon_blue_noise.S");
    println!("cargo:rerun-if-changed=csrc/vda_neon_row_diff.S");
    println!("cargo:rerun-if-changed=csrc/vda/vda_neon_ops.h");

    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR is required"));
    let arch = env::var("CARGO_CFG_TARGET_ARCH").expect("CARGO_CFG_TARGET_ARCH is required");
    let (cc, ar) = if arch == "arm" {
        ("arm-linux-gnueabihf-gcc".to_owned(), "arm-linux-gnueabihf-ar".to_owned())
    } else {
        (env::var("CC").unwrap_or_else(|_| "gcc".to_owned()), "ar".to_owned())
    };
    let sources: &[(&str, &str)] = if arch == "arm" {
        &[
            ("csrc/blue_noise_lut.c", "blue_noise_lut.o"),
            ("csrc/vda_neon_blue_noise.S", "vda_neon_blue_noise.o"),
            ("csrc/vda_neon_row_diff.S", "vda_neon_row_diff.o"),
        ]
    } else {
        &[("csrc/blue_noise_lut.c", "blue_noise_lut.o")]
    };
    for &(source, object) in sources {
        let mut cmd = Command::new(&cc);
        cmd.args(["-O2"]);
        if arch == "arm" {
            cmd.args(["-mcpu=cortex-a9", "-mfpu=neon", "-mfloat-abi=hard", "-ffreestanding", "-fno-stack-protector"]);
        }
        cmd.args(["-Icsrc", "-c", source, "-o"]);
        cmd.arg(out_dir.join(object));
        run(cmd);
    }
    let archive = out_dir.join("libvmini_neon.a");
    let mut cmd = Command::new(ar);
    cmd.arg("rcs").arg(&archive);
    for &(_, object) in sources {
        cmd.arg(out_dir.join(object));
    }
    run(cmd);
    println!("cargo:rustc-link-search=native={}", out_dir.display());
    println!("cargo:rustc-link-lib=static=vmini_neon");
}
