{ pkgs, ... }: {
  channel = "stable-23.11";
  packages = [
    pkgs.rustc
    pkgs.cargo
    pkgs.gcc
    pkgs.pkg-config      # Critical for finding system libs
    pkgs.liburing        # The raw kernel interface (io_uring)
    pkgs.ethtool         # For NIC control
    pkgs.numactl         # For CPU Pinning
    pkgs.openssl         # For crypto signatures
  ];

  env = {
    RUST_BACKTRACE = "1";
    AVEG_ROLE = "reactor";
    # Point to the local system library path
    PKG_CONFIG_PATH = "${pkgs.liburing}/lib/pkgconfig";
  };
}
