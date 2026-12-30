# frozen_string_literal: true

# ruby packaging/homebrew/render_test.rb
# Offline check of render.rb. Names and layout follow release-binaries.yml
# (<binary>-<tag>-<triple>.tar.gz); the sha256s are made up, so this proves the
# renderer, NOT a real release. Real assets are exercised by release-homebrew.yml.
require "minitest/autorun"
require "tmpdir"
require "open3"

class RenderTest < Minitest::Test
  RENDER = File.join(__dir__, "render.rb")
  TAG = "v0.7.0"
  TRIPLES = %w[aarch64-apple-darwin x86_64-apple-darwin x86_64-unknown-linux-gnu].freeze
  BINS = %w[vox vox-lsp vox-ml-cli voxup vox-langtool].freeze

  def sums(skip: nil)
    BINS.product(TRIPLES).each_with_index.map do |(b, t), i|
      f = "#{b}-#{TAG}-#{t}.tar.gz"
      "#{(i + 1).to_s(16).rjust(64, "0")}  #{f}\n" unless f == skip
    end.compact.join
  end

  def run_render(checksums, tag: TAG)
    Dir.mktmpdir do |d|
      File.write("#{d}/checksums.txt", checksums)
      out, err, st = Open3.capture3("ruby", RENDER, tag, "#{d}/checksums.txt", "#{d}/out")
      files = Dir["#{d}/out/*.rb"].to_h { |f| [File.basename(f), File.read(f)] }
      yield out + err, st, files
    end
  end

  def test_renders_three_valid_formulae
    run_render(sums) do |_, st, files|
      assert st.success?
      assert_equal %w[vox-full.rb vox-minimal.rb vox.rb], files.keys.sort
      files.each_value do |src|
        _, err, ok = Open3.capture3("ruby", "-c", stdin_data: src)
        assert ok.success?, err
      end
      assert_includes files["vox-full.rb"], "class VoxFull < Formula"
      assert_includes files["vox.rb"], "vox-#{TAG}-aarch64-apple-darwin.tar.gz"
      refute_match(/vox-ml-cli|voxup/, files["vox.rb"])
    end
  end

  # The archive of vox also holds its daemon; archives of older releases do not.
  def test_daemon_is_installed_next_to_vox_when_the_archive_has_it
    line = 'bin.install "vox-orchestrator-d" if File.exist?("vox-orchestrator-d")'
    run_render(sums) do |_, _, files|
      %w[vox.rb vox-full.rb].each { |f| assert_match(/bin\.install "vox"\n\s+#{Regexp.escape(line)}$/, files[f]) }
      refute_includes files["vox-minimal.rb"], "vox-orchestrator-d"
    end
  end

  def test_missing_asset_aborts_naming_the_file
    run_render(sums(skip: "voxup-#{TAG}-x86_64-apple-darwin.tar.gz")) do |out, st, _|
      refute st.success?
      assert_includes out, "voxup-#{TAG}-x86_64-apple-darwin.tar.gz"
    end
  end

  def test_bad_tag_rejected
    run_render(sums, tag: "latest") { |_, st, _| refute st.success? }
  end
end
