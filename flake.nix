{
  outputs = { self, ... }:
    {
      nixosModules.waveflow-acquisition = {
        imports = [ ./nix/module.nix ];
      };
    };
}
