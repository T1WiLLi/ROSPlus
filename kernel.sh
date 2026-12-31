#!/bin/bash
set -euo pipefail
export ARCH=arm64 CROSS_COMPILE=aarch64-linux-gnu-
if [ ! -d linux ]; then
  curl -fL --retry 3 https://codeload.github.com/raspberrypi/linux/tar.gz/db05c4420caaaac9346a91f9f7380fc96ed0a62d -o kernel.tar.gz
  mkdir linux
  tar xf kernel.tar.gz --strip-components=1 -C linux
fi
cd linux
make bcm2711_defconfig
sed -i 's/^\(CONFIG_.*\)=m$/# \1 is not set/' .config
for opt in DEBUG_INFO_DWARF_TOOLCHAIN_DEFAULT DEBUG_INFO_BTF DEBUG_KERNEL FTRACE KVM VIRTUALIZATION DRM SOUND MEDIA_SUPPORT USB_SUPPORT BRCMDBG WLAN_VENDOR_ATH WIRELESS_EXT BSD_PROCESS_ACCT IKCONFIG; do
  scripts/config -d "$opt"
done
for opt in DEBUG_INFO_NONE WLAN WLAN_VENDOR_BROADCOM BRCMFMAC_SDIO FAT_FS VFAT_FS NLS_CODEPAGE_437 NLS_ISO8859_1 NLS_UTF8 DEVTMPFS_MOUNT UNIX98_PTYS TMPFS_POSIX_ACL CRYPTO_AES CRYPTO_CCM CRYPTO_SHA256 CRYPTO_HMAC PACKET; do
  scripts/config -e "$opt"
done
for opt in CFG80211 BRCMUTIL BRCMFMAC RFKILL; do scripts/config -m "$opt"; done
scripts/config --set-val NR_CPUS 4 --set-val CMA_SIZE_MBYTES 8 --set-str LOCALVERSION "-rsos" -d LOCALVERSION_AUTO
make olddefconfig
for opt in EXT4_FS MMC_BLOCK MMC_SDHCI_IPROC MMC_BCM2835_MMC VFAT_FS DEVTMPFS INET UNIX BRCMFMAC_SDIO; do
  grep -qx "CONFIG_$opt=y" .config || { echo "Missing $opt"; exit 1; }
done
grep -qx CONFIG_BRCMFMAC=m .config
make -j8 Image modules broadcom/bcm2711-rpi-4-b.dtb
make INSTALL_MOD_PATH="$PWD/../modules" INSTALL_MOD_STRIP=1 modules_install
