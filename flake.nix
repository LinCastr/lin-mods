{
  description = "Native Linux mod manager for Steam, Heroic, Lutris and Bottles games";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs = { self, nixpkgs }:
    let
      pkgs = nixpkgs.legacyPackages.x86_64-linux;
      linmods = pkgs.callPackage ./packaging/package.nix { };
    in
    {
      packages.x86_64-linux = { inherit linmods; default = linmods; };
      # For a system's configuration: nixpkgs.overlays = [ linmods.overlays.default ];
      overlays.default = final: _: { linmods = final.callPackage ./packaging/package.nix { }; };
    };
}
