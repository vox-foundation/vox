# scoop-vox

[Scoop](https://scoop.sh) bucket for [Vox](https://voxlang.org). Manifests in
`bucket/` are rendered and pushed by the `Release - Scoop bucket` workflow in
[vox-foundation/vox](https://github.com/vox-foundation/vox) from the real
`checksums.txt` of each published stable release. Do not edit them by hand.

```powershell
scoop bucket add vox https://github.com/vox-foundation/scoop-vox
scoop install vox
```

Manifests: `vox` (vox, vox-lsp), `vox-minimal` (vox-langtool),
`vox-full` (vox, vox-lsp, vox-ml-cli, voxup). Windows x64 only.
Desktop app (Axis) is not packaged here. License: Apache-2.0.
