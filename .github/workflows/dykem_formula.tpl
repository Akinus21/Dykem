class Dykem < Formula
  desc "Zim-like notes app: Markdown files, live-rendered editor, git sync"
  homepage "https://github.com/Akinus21/dykem"
  version "{{VERSION}}"
  url "{{URL}}"
  sha256 "{{SHA256}}"

  depends_on "gtk4"
  depends_on "libadwaita"

  def install
    bin.install "dykem" => "dykem.bin"

    (bin/"dykem").write <<~SH
      #!/bin/bash
      cd "$(dirname "#{bin}/dykem.bin")"
      exec ./dykem.bin "$@"
    SH
  end

  test do
    assert_match "dykem", shell_output("#{bin}/dykem --version 2>&1 || true")
  end
end
