class Dykem < Formula
  desc "Zim-like notes app: Markdown files, live-rendered editor, git sync"
  homepage "https://github.com/Akinus21/dykem"
  version "{{VERSION}}"
  url "{{URL}}"
  sha256 "{{SHA256}}"

  depends_on "gtk4"
  depends_on "libadwaita"

  resource "desktop" do
    url "https://github.com/Akinus21/dykem/releases/download/v{{VERSION}}/com.akinus21.dykem.desktop"
    sha256 "{{DESKTOP_SHA256}}"
  end

  resource "icon" do
    url "https://github.com/Akinus21/dykem/releases/download/v{{VERSION}}/com.akinus21.dykem.svg"
    sha256 "{{ICON_SHA256}}"
  end

  def install
    bin.install "dykem" => "dykem.bin"

    (bin/"dykem").write <<~SH
      #!/bin/bash
      cd "$(dirname "#{bin}/dykem.bin")"
      exec ./dykem.bin "$@"
    SH

    resource("desktop").stage do
      (share/"applications").install "com.akinus21.dykem.desktop"
    end

    resource("icon").stage do
      (share/"icons/hicolor/scalable/apps").install "com.akinus21.dykem.svg"
    end
  end

  test do
    assert_match "dykem", shell_output("#{bin}/dykem --version 2>&1 || true")
  end
end
