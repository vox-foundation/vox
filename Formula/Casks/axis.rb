# Homebrew cask for Axis (the Vox desktop app).
#
# STATUS: template / source of truth in this repo. Nothing publishes this cask
# until a tap dispatch exists (see Formula/README.md). Do not tell users to
# `brew install --cask axis` as if it were live.
#
# WHY A CASK, NOT A FORMULA
# -------------------------
# A formula installs to the Cellar. Putting an .app in /Applications requires a
# cask. The CLI stays on the `voxlang` formula (not `vox` — that name is the
# VOX music player in homebrew-cask).
#
# DEPENDS ON CLI
# --------------
# Axis launches tools via the `vox` sidecar and `vox gui` / `vox axis`. The
# cask depends on the `voxlang` formula so one qualified install supplies both.
cask "axis" do
  version "0.6.0-rc.0"
  sha256 :no_check # fill from release checksums.txt when publishing

  # Replace with the published DMG / appcast asset once release-gui ships it.
  url "https://github.com/vox-foundation/vox/releases/download/v#{version}/axis-v#{version}-aarch64-apple-darwin.tar.gz"
  name "Axis"
  desc "Axis — the Vox desktop shell"
  homepage "https://voxlang.org"

  depends_on formula: "voxlang"

  # Portable archive layout from release-gui: Vox.app at archive root when present.
  app "Vox.app", target: "Vox.app"

  zap trash: [
    "~/Library/Application Support/org.vox-foundation.gui",
    "~/Library/Caches/org.vox-foundation.gui",
    "~/Library/Preferences/org.vox-foundation.gui.plist",
  ]
end
