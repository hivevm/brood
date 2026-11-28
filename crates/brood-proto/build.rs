// Compiles the protocol with protox, so the build needs no protoc binary
// (OPS-protos-compiled-without-protoc).
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let proto = "brood/v1/brood.proto";
    println!("cargo:rerun-if-changed=proto/{proto}");
    let descriptors = protox::compile([proto], ["proto"])?;
    // No transport: the client runs over an Exec Tunnel, and the server must not link one.
    tonic_prost_build::configure()
        .build_transport(false)
        .compile_fds(descriptors)?;
    Ok(())
}
