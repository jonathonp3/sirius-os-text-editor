%global debug_package %{nil}

# Replaced by scripts/build-srpm.sh. The source tarball keeps the raw Cargo
# version; RPM Version must not contain a hyphen.
%global _sagitta_source_version @SAGITTA_VERSION@
%global _sagitta_rpm_version %(echo %{_sagitta_source_version} | tr '-' '.')

Name:           sirius-os-text-editor
Version:        %{_sagitta_rpm_version}
Release:        1%{?dist}
Summary:        Native text editor for Sirius OS
License:        MIT
URL:            https://github.com/jonathonp3/sirius-os-text-editor
BuildArch:      x86_64

BuildRequires:  cargo
BuildRequires:  rust
BuildRequires:  gcc
BuildRequires:  gcc-c++
BuildRequires:  make
BuildRequires:  binutils
BuildRequires:  pkgconf-pkg-config
BuildRequires:  gtk4-devel
BuildRequires:  libadwaita-devel
BuildRequires:  gtksourceview5-devel
BuildRequires:  libspelling-devel
BuildRequires:  libicu-devel

Requires:       gtk4
Requires:       libadwaita
Requires:       gtksourceview5
Requires:       libspelling
Requires:       libicu
Requires:       hunspell-en

Source0:        sirius-os-text-editor-%{_sagitta_source_version}.tar.gz
Source1:        sirius-os-text-editor-%{_sagitta_source_version}-vendor.tar.xz

%description
Sagitta is the native text editor for Sirius OS. It is a Rust GTK4 and
libadwaita application with tabs, GtkSourceView editing, libspelling
spell checking, recent documents, and a bottom find bar.

This package installs the Sagitta binary, desktop entry, SVG and PNG icons,
AppStream metadata, license, and README. It uses the system GtkSourceView,
libspelling, ICU, and Hunspell English dictionaries.

%prep
%setup -q -n sirius-os-text-editor-%{_sagitta_source_version}
tar -xJf %{SOURCE1}
mkdir -p .cargo
cat > .cargo/config.toml <<'EOF'
[source.crates-io]
replace-with = "vendored-sources"

[source.vendored-sources]
directory = "vendor"
EOF

%build
export CARGO_NET_OFFLINE=true
cargo build --release --locked --offline

%install
install -Dpm0755 target/release/sagitta %{buildroot}%{_bindir}/sagitta
install -Dpm0644 packaging/org.siriusos.Sagitta.desktop \
  %{buildroot}%{_datadir}/applications/org.siriusos.Sagitta.desktop
install -Dpm0644 packaging/org.siriusos.Sagitta.svg \
  %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/org.siriusos.Sagitta.svg
install -Dpm0644 packaging/org.siriusos.Sagitta.png \
  %{buildroot}%{_datadir}/icons/hicolor/256x256/apps/org.siriusos.Sagitta.png
install -Dpm0644 packaging/org.siriusos.Sagitta.metainfo.xml \
  %{buildroot}%{_datadir}/metainfo/org.siriusos.Sagitta.metainfo.xml

%post
update-desktop-database -q %{_datadir}/applications 2>/dev/null || :
gtk-update-icon-cache -q %{_datadir}/icons/hicolor 2>/dev/null || :
appstreamcli refresh-cache --force 2>/dev/null || :

%postun
update-desktop-database -q %{_datadir}/applications 2>/dev/null || :
gtk-update-icon-cache -q %{_datadir}/icons/hicolor 2>/dev/null || :
appstreamcli refresh-cache --force 2>/dev/null || :

%files
%{_bindir}/sagitta
%{_datadir}/applications/org.siriusos.Sagitta.desktop
%{_datadir}/icons/hicolor/scalable/apps/org.siriusos.Sagitta.svg
%{_datadir}/icons/hicolor/256x256/apps/org.siriusos.Sagitta.png
%{_datadir}/metainfo/org.siriusos.Sagitta.metainfo.xml
%license LICENSE
%doc README.md

%changelog
* Fri Jan 02 2027 Jonathon P <jonathon@sirius-os> - 0.1.29-1
- Add live agent support: a local control socket and MCP stdio server for
  listing, reading, opening, editing, saving, and activating open documents.
- Apply batched live-buffer edits as one normal GtkSourceView undo group.

* Thu Jan 01 2027 Jonathon P <jonathon@sirius-os> - 0.1.28-1
- Ignore empty command-line path arguments so quoted launcher field codes
  cannot open Sagitta’s current folder.

* Thu Jan 01 2027 Jonathon P <jonathon@sirius-os> - 0.1.27-1
- Reject folders opened from the file chooser or command line with a clear
  message instead of an OS directory-read error.

* Wed Dec 30 2026 Jonathon P <jonathon@sirius-os> - 0.1.25-1
- Add the initial COPR RPM for Wolf-OS.
- Build with vendored Cargo dependencies for offline COPR builds.
