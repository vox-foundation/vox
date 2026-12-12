# frozen_string_literal: true

# Render the Homebrew formulae for one Vox release from its checksums.txt.
#
#   ruby packaging/homebrew/render.rb <tag> <checksums.txt> <out-dir> [download-base]
#
# Tiers mirror contracts/distribution/profiles.v1.yaml (the desktop app is a
# cask, not a formula, so it is not part of these):
#   vox-minimal  vox-langtool
#   vox          vox, vox-lsp                          (default tier)
#   vox-full     vox, vox-lsp, vox-ml-cli, voxup       (full tier)
# Archive names are release-binaries.yml's: <binary>-<tag>-<triple>.tar.gz.
# download-base only exists so a fixture server can stand in for GitHub.

require "erb"
require "fileutils"

DEFAULT_BASE = "https://github.com/vox-foundation/vox/releases/download"

PLATFORMS = [
  ["on_macos", [["on_arm", "aarch64-apple-darwin"], ["on_intel", "x86_64-apple-darwin"]]],
  ["on_linux", [["on_intel", "x86_64-unknown-linux-gnu"]]],
].freeze

VERSION_TEST = 'assert_match "vox #{version.major_minor_patch}", shell_output("#{bin}/vox --version")'
VOX_TESTS = [
  VERSION_TEST,
  'assert_match "recommended", shell_output("#{bin}/vox commands --recommended")',
  # vox-lsp serves JSON-RPC on stdio and exits on immediate EOF.
  'system "sh", "-c", "#{bin}/vox-lsp < /dev/null"',
].freeze

TIERS = {
  "vox-minimal" => {
    klass: "VoxMinimal", desc: "Language toolchain for Vox, minimal tier (vox-langtool only)",
    binaries: %w[vox-langtool], conflicts: [],
    tests: ['assert_match "Usage", shell_output("#{bin}/vox-langtool --help")'],
  },
  "vox" => {
    klass: "Vox", desc: "Language CLI and server for Vox, default tier (without the Axis app)",
    binaries: %w[vox vox-lsp], conflicts: %w[vox-full], tests: VOX_TESTS,
  },
  "vox-full" => {
    klass: "VoxFull", desc: "CLI, language server, ML CLI and voxup for Vox, full tier (without the Axis app)",
    binaries: %w[vox vox-lsp vox-ml-cli voxup], conflicts: %w[vox],
    tests: VOX_TESTS + [
      'assert_match "Usage", shell_output("#{bin}/vox-ml-cli --help")',
      'assert_match "voxup", shell_output("#{bin}/voxup --version")',
    ],
  },
}.freeze

def parse_checksums(text)
  text.each_line.with_object({}) do |line, h|
    sha, file = line.split
    h[file] = sha if file && sha =~ /\A\h{64}\z/
  end
end

def render(name, tier, tag, sums, base)
  platforms = PLATFORMS.map do |os, arches|
    [os, arches.map do |arch, triple|
      [arch, tier[:binaries].to_h do |bin|
        file = "#{bin}-#{tag}-#{triple}.tar.gz"
        sha = sums.fetch(file) { abort "checksums.txt has no #{file}" }
        [bin, { url: "#{base}/#{tag}/#{file}", sha256: sha }]
      end]
    end]
  end
  tpl = ERB.new(File.read(File.join(__dir__, "formula.rb.erb")), trim_mode: "-")
  tpl.result_with_hash(
    name: name, klass: tier[:klass], desc: tier[:desc], version: tag.sub(/\Av/, ""),
    conflicts: tier[:conflicts], binaries: tier[:binaries], tests: tier[:tests], platforms: platforms
  )
end

if $PROGRAM_NAME == __FILE__
  tag, checksums, out, base = ARGV
  abort "usage: render.rb <tag> <checksums.txt> <out-dir> [download-base]" unless out
  abort "tag must look like v1.2.3 or v1.2.3-rc.1: #{tag}" unless tag.match?(/\Av\d+\.\d+\.\d+(-[0-9A-Za-z.]+)?\z/)
  sums = parse_checksums(File.read(checksums))
  FileUtils.mkdir_p(out)
  TIERS.each do |name, tier|
    File.write(File.join(out, "#{name}.rb"), render(name, tier, tag, sums, base || DEFAULT_BASE))
    puts "wrote #{out}/#{name}.rb"
  end
end
