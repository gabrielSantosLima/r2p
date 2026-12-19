use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR")?);
    let proto_root = manifest_dir.join("../../../protocol");
    let protos = [
        proto_root.join("r2p/v1/common.proto"),
        proto_root.join("r2p/v1/pairing.proto"),
        proto_root.join("r2p/v1/session.proto"),
        proto_root.join("r2p/v1/input.proto"),
        proto_root.join("r2p/v1/gamepad.proto"),
        proto_root.join("r2p/v1/media.proto"),
        proto_root.join("r2p/v1/control.proto"),
    ];

    for proto in &protos {
        println!("cargo:rerun-if-changed={}", proto.display());
    }

    let protoc = protoc_bin_vendored::protoc_bin_path()?;
    let mut config = prost_build::Config::new();
    config.protoc_executable(protoc);
    config.compile_protos(&protos, &[proto_root])?;

    Ok(())
}
