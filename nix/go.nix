{ pkgs }:
let
  version = "1.26.11";
  archive = {
    x86_64-linux = {
      arch = "amd64";
      sha256 = "9849f4e04ee35303714e34fbc3ac8ab44ea3e448a95aa182f91e3b9b79c710ec";
    };
    aarch64-linux = {
      arch = "arm64";
      sha256 = "6c2f29b458b5add0835f18b776f69c8881a6d88428f1484a6da55755e620757e";
    };
  }.${pkgs.stdenv.hostPlatform.system};
in
pkgs.stdenvNoCC.mkDerivation {
  pname = "go";
  inherit version;
  src = pkgs.fetchurl {
    url = "https://go.dev/dl/go${version}.linux-${archive.arch}.tar.gz";
    inherit (archive) sha256;
  };
  dontBuild = true;
  dontFixup = true;
  installPhase = ''
    runHook preInstall
    mkdir -p "$out"
    cp -R . "$out/"
    runHook postInstall
  '';
}
