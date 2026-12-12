# frozen_string_literal: true

require "minitest/autorun"
require "tmpdir"
require_relative "render"

class ScoopRenderTest < Minitest::Test
  R = ScoopRender
  # Real `gh release list -R vox-foundation/vox` tags (2026-12-11), all drafts today.
  REAL_TAGS = %w[v0.7.0-rc.2 v9.8 nightly-20261126 v9.0 v7.6 v7.5 nightly-20261114 v6.8].freeze
  H = "ab" * 32

  def sums(extra = {})
    R::MANIFESTS.values.flat_map { |_, bins| bins }.uniq.each_with_index.to_h { |b, i| [R.asset(b, "0.7.0"), format("%02x", i + 1) * 32] }.merge(extra)
  end

  def test_renders_real_hashes_for_all_tiers
    out = R.render_all("v0.7.0", sums)
    full = JSON.parse(out["vox-full.json"])
    assert_equal 4, full["architecture"]["64bit"]["hash"].length
    assert_equal full["architecture"]["64bit"]["url"].length, full["architecture"]["64bit"]["hash"].length
    assert_kind_of String, JSON.parse(out["vox-minimal.json"])["architecture"]["64bit"]["hash"]
    out.each_value { |j| refute_match(/0{16}/, j) }
  end

  def test_rejects_placeholder_hashes
    ["0" * 64, "0" * 63 + "2", "xyz", "ab" * 31].each do |bad|
      s = sums(R.asset("vox", "0.7.0") => bad)
      assert_raises(R::Error, bad) { R.render_all("v0.7.0", s) }
    end
  end

  def test_missing_asset_fails_closed
    s = sums
    s.delete(R.asset("voxup", "0.7.0"))
    assert_raises(R::Error) { R.render_all("v0.7.0", s) }
  end

  def test_prerelease_and_milestone_tags_refused
    %w[v0.7.0-rc.2 v9.8 nightly-20261126 0.7.0].each { |t| assert_raises(R::Error, t) { R.render_all(t, sums) } }
  end

  def test_verifies_hash_against_downloaded_asset
    Dir.mktmpdir do |d|
      files = R::MANIFESTS.values.flat_map { |_, b| b }.uniq.map { |b| R.asset(b, "0.7.0") }
      s = files.to_h { |f| File.write(File.join(d, f), "zip #{f}"); [f, Digest::SHA256.file(File.join(d, f)).hexdigest] }
      assert_equal 3, R.render_all("v0.7.0", s, d).length
      File.write(File.join(d, files.first), "tampered")
      assert_raises(R::Error) { R.render_all("v0.7.0", s, d) }
    end
  end

  def test_parse_checksums_handles_sha256sum_format
    assert_equal({ "a.zip" => H }, R.parse_checksums("#{H}  a.zip\nnot a line\n"))
  end

  def test_checkver_regex_ignores_stale_milestone_and_prerelease_tags
    page = ->(t) { %(<a href="/vox-foundation/vox/releases/tag/#{t}") }
    REAL_TAGS.each { |t| assert_nil R::CHECKVER_REGEX.match(page.(t)), t }
    assert_equal "0.7.0", R::CHECKVER_REGEX.match(page.("v0.7.0"))[1]
    assert_equal "0.10.2", R::CHECKVER_REGEX.match(page.("v0.10.2"))[1]
  end

  def test_manifest_checkver_uses_the_restricted_regex
    m = JSON.parse(R.render_all("v0.7.0", sums)["vox.json"])
    assert_equal R::CHECKVER_REGEX.source, m["checkver"]["regex"]
  end
end
