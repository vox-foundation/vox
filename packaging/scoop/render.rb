#!/usr/bin/env ruby
# frozen_string_literal: true

# Renders the Scoop manifests (vox, vox-minimal, vox-full) for one published
# release from its real `checksums.txt`. Nothing is ever committed with
# placeholder hashes: every hash is parsed from checksums.txt, rejected if it
# looks like a placeholder, and (with --assets-dir) re-computed from the
# downloaded zip and compared.
#
#   ruby packaging/scoop/render.rb --tag v0.7.0 --checksums checksums.txt \
#        [--assets-dir DIR] --out bucket

require "digest"
require "json"
require "optparse"

module ScoopRender
  REPO = "vox-foundation/vox"
  TRIPLE = "x86_64-pc-windows-msvc"
  # Stable semver tags only (no hyphenated pre-release, no v9.8-style milestone tags).
  STABLE_TAG = /\Av(\d+)\.(\d+)\.(\d+)\z/.freeze
  # Scoop `checkver.github` scans the /releases/latest page; this regex only
  # accepts a v0.x.y tag, so a stale milestone tag (v9.8) yields "no match"
  # instead of a bogus version.
  CHECKVER_REGEX = %r{/releases/tag/v(0\.\d+\.\d+)"}.freeze

  # name => [description, binaries]; tiers follow contracts/distribution/profiles.v1.yaml
  MANIFESTS = {
    "vox" => ["Vox language toolchain: the agentic vox CLI plus the vox-lsp language server (default tier)",
              %w[vox vox-lsp]],
    "vox-minimal" => ["Vox language toolchain only (vox-langtool: check, fmt, run, build); no orchestrator or models (minimal tier)",
                      %w[vox-langtool]],
    "vox-full" => ["Everything: vox CLI, vox-lsp, vox-ml-cli and voxup (full tier; the desktop app is not included)",
                   %w[vox vox-lsp vox-ml-cli voxup]]
  }.freeze

  class Error < StandardError; end

  module_function

  def placeholder?(hash)
    hash.delete("0").length < 8 # all-zero or 0000...0002-style fakes
  end

  def valid_hash?(hash)
    hash.match?(/\A[0-9a-f]{64}\z/) && !placeholder?(hash)
  end

  def parse_checksums(text)
    text.each_line.each_with_object({}) do |line, h|
      m = line.strip.match(/\A([0-9a-fA-F]{64})\s+\*?(\S+)\z/)
      h[m[2]] = m[1].downcase if m
    end
  end

  def asset(bin, version)
    "#{bin}-v#{version}-#{TRIPLE}.zip"
  end

  def one_or_many(list)
    list.length == 1 ? list.first : list
  end

  def manifest(name, version, sums, assets_dir = nil)
    raise Error, "tag is not a stable semver version: #{version}" unless STABLE_TAG.match?("v#{version}")

    desc, bins = MANIFESTS.fetch(name)
    files = bins.map { |b| asset(b, version) }
    hashes = files.map do |f|
      h = sums[f] or raise Error, "#{f} missing from checksums.txt"
      raise Error, "#{f}: placeholder or malformed sha256 #{h.inspect}" unless valid_hash?(h)

      if assets_dir
        actual = Digest::SHA256.file(File.join(assets_dir, f)).hexdigest
        raise Error, "#{f}: checksums.txt says #{h} but the downloaded asset hashes to #{actual}" unless actual == h
      end
      h
    end
    base = "https://github.com/#{REPO}/releases/download/v"
    {
      "version" => version,
      "description" => desc,
      "homepage" => "https://voxlang.org",
      "license" => "Apache-2.0",
      "architecture" => { "64bit" => { "url" => one_or_many(files.map { |f| "#{base}#{version}/#{f}" }),
                                       "hash" => one_or_many(hashes) } },
      "bin" => one_or_many(bins.map { |b| "#{b}.exe" }),
      "checkver" => { "github" => "https://github.com/#{REPO}", "regex" => CHECKVER_REGEX.source },
      "autoupdate" => {
        "architecture" => { "64bit" => { "url" => one_or_many(bins.map { |b| "#{base}$version/#{asset(b, '$version')}" }) } },
        "hash" => { "url" => "#{base}$version/checksums.txt", "regex" => "$sha256\\s+$basename" }
      }
    }
  end

  def render_all(tag, sums, assets_dir = nil)
    raise Error, "tag #{tag.inspect} is not a stable vX.Y.Z tag" unless STABLE_TAG.match?(tag)

    MANIFESTS.keys.each_with_object({}) do |name, out|
      out["#{name}.json"] = JSON.pretty_generate(manifest(name, tag.delete_prefix("v"), sums, assets_dir), indent: "    ") + "\n"
    end
  end
end

if $PROGRAM_NAME == __FILE__
  o = {}
  OptionParser.new do |p|
    p.on("--tag T") { |v| o[:tag] = v }
    p.on("--checksums F") { |v| o[:sums] = v }
    p.on("--assets-dir D") { |v| o[:assets] = v }
    p.on("--out D") { |v| o[:out] = v }
  end.parse!
  begin
    files = ScoopRender.render_all(o.fetch(:tag), ScoopRender.parse_checksums(File.read(o.fetch(:sums))), o[:assets])
    files.each { |n, body| File.write(File.join(o.fetch(:out), n), body) }
    puts "rendered #{files.keys.join(', ')} for #{o[:tag]}"
  rescue ScoopRender::Error, KeyError => e
    warn "scoop render FAILED: #{e.message}"
    exit 1
  end
end
