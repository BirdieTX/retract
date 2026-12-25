# One source package gives two packages for users:
#
#   retract      the GTK app, for GNOME
#   retract-qt   the Qt app, for KDE Plasma
#
# Each package is complete, so you can install one of them or both.

%global app_id io.github.birdietx.Retract

Name:           retract
Version:        0.8.0
Release:        1%{?dist}
Summary:        Take your personal data back from data brokers (GTK)

# Retract: Apache-2.0
# Bundled Python back end (f*ck_data_brokers): MIT
# Bundled Rust crates: see LICENSE.dependencies and cargo-vendor.txt
License:        Apache-2.0 AND MIT AND BSD-3-Clause AND Unicode-3.0 AND Zlib AND (Apache-2.0 OR MIT) AND (MIT OR Unlicense)
URL:            https://github.com/BirdieTX/retract
Source0:        %{url}/archive/v%{version}/%{name}-%{version}.tar.gz
# Made with packaging/make-sources.sh (cargo vendor).
Source1:        %{name}-%{version}-vendor.tar.xz

BuildRequires:  cargo-rpm-macros >= 24
BuildRequires:  gcc
BuildRequires:  gcc-c++
BuildRequires:  pkgconfig(gtk4)
BuildRequires:  glib2-devel
BuildRequires:  pkgconfig(libadwaita-1)
BuildRequires:  qt6-rpm-macros
BuildRequires:  qt6-qtbase-devel
BuildRequires:  qt6-qtdeclarative-devel
BuildRequires:  desktop-file-utils
BuildRequires:  appstream
# The tests start the Python back end.
BuildRequires:  python3

Requires:       python3
Requires:       hicolor-icon-theme

%description
Data brokers collect and sell personal data. Retract writes emails that ask
them to delete yours, and helps you to follow the answers. This package has
the GTK app, for GNOME. This is an early test version.

# -------------------------------------------------------------------------
%package        qt
Summary:        Take your personal data back from data brokers (Qt)
Requires:       python3
Requires:       hicolor-icon-theme
# QML modules (QtQuick, Controls, Layouts) and the SVG plugin are not found by
# the automatic dependency generator.
Requires:       qt6-qtdeclarative%{?_isa}
Requires:       qt6-qtsvg%{?_isa}

%description    qt
Data brokers collect and sell personal data. Retract writes emails that ask
them to delete yours, and helps you to follow the answers. This package has
the Qt app, for KDE Plasma. This is an early test version.

# -------------------------------------------------------------------------
%prep
%autosetup -n %{name}-%{version} -p1 -a1
%cargo_prep -v vendor

%build
export QMAKE=%{_qt6_qmake}
%cargo_build
%{cargo_license_summary}
%{cargo_license} > LICENSE.dependencies
%{cargo_vendor_manifest}

%install
install -Dpm0755 target/rpm/retract    %{buildroot}%{_bindir}/retract
install -Dpm0755 target/rpm/retract-qt %{buildroot}%{_bindir}/retract-qt

for id in %{app_id} %{app_id}.Qt; do
    install -Dpm0644 data/$id.desktop      %{buildroot}%{_datadir}/applications/$id.desktop
    install -Dpm0644 data/$id.metainfo.xml %{buildroot}%{_metainfodir}/$id.metainfo.xml
    # Both apps have the same icon, but each one needs its own name.
    install -Dpm0644 data/icons/%{app_id}.svg \
        %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/$id.svg
done

%check
desktop-file-validate %{buildroot}%{_datadir}/applications/*.desktop
appstreamcli validate --no-net %{buildroot}%{_metainfodir}/*.metainfo.xml
export QMAKE=%{_qt6_qmake}
%cargo_test

# -------------------------------------------------------------------------
%files
%license LICENSE LICENSE.dependencies cargo-vendor.txt
%doc README.md
%{_bindir}/retract
%{_datadir}/applications/%{app_id}.desktop
%{_metainfodir}/%{app_id}.metainfo.xml
%{_datadir}/icons/hicolor/scalable/apps/%{app_id}.svg

%files qt
%license LICENSE LICENSE.dependencies cargo-vendor.txt
%doc README.md
%{_bindir}/retract-qt
%{_datadir}/applications/%{app_id}.Qt.desktop
%{_metainfodir}/%{app_id}.Qt.metainfo.xml
%{_datadir}/icons/hicolor/scalable/apps/%{app_id}.Qt.svg

%changelog
* Fri Dec 25 2026 Birdie <birdietx@users.noreply.github.com> - 0.8.0-1
- First public test version
