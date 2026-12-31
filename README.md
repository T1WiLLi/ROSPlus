# ROSPlus 0.4.4 — Raspberry Pi 4 Model B

[Télécharger la dernière version](https://github.com/T1WiLLi/ROSPlus/releases/latest) · [Contribuer](CONTRIBUTING.md) · [Sécurité](SECURITY.md)

Pour une nouvelle carte, écrire `ROSPlus.img.xz` avec Raspberry Pi Imager en mode image personnalisée. Sur la partition FAT, copier `rsos.example.toml` vers `rsos.toml`, renseigner le pays, le Wi-Fi et sa clé SSH **publique**. Le premier démarrage configure le Pi. Se connecter avec `ssh adminpi@rustserver.local` ou utiliser son adresse IP.

Le bureau vérifie les versions publiques à la connexion puis chaque heure. Cliquer sur la notification ou sur le bouton de la barre pour ouvrir les mises à jour. Consulter les nouveautés, télécharger le paquet signé, le vérifier, appliquer puis confirmer après reconnexion. Depuis le terminal intégré, `rsp update --github` affiche les notes et `rsp update --download` prépare le paquet. Seul le bureau est remplacé. Désactiver `trust_official_updates` avant le premier démarrage pour limiter la confiance aux clés locales.

Dans Fichiers, utiliser le clic droit ou les raccourcis `P` (épingler), `*` (épinglés), `I` (propriétés) et `Y` (copier le chemin). Choisir la vue de démarrage dans Réglages.

## Administration du bureau

| Touche | Application | Utilisation |
|---|---|---|
| 3 | Moniteur | Historique CPU et RAM de 90 échantillons, quatre cœurs sur Pi 4, charge Linux, disque et débits. Filtrer par nom ou PID avec `/`, trier par CPU ou RAM avec `s`, ouvrir la fiche avec Entrée ou un clic. CPU en part de la machine et RSS en octets décimaux. |
| 8 | Services | `r` recharge les unités systemd, `/` filtre la liste. Entrée ou clic ouvre les actions. Les services en échec apparaissent en premier. Échap revient à la liste. |
| 9 | Comptes | Sélectionner un utilisateur pour consulter ses groupes. `+` crée un agent local préfixé `rsp-`. Installer sa clé publique Ed25519 depuis sa fiche. Révoquer la clé empêche les nouvelles connexions. |
| 0 | Alertes | Coller une URL HTTPS, confirmer, envoyer un test puis activer la surveillance. Modifier un seuil avec Entrée. La valeur 0 désactive la règle. Changer l’URL suspend les envois. |

**Droits du Pi existant.** Le bureau signé seul fournit les listes, les détails, les avertissements récents filtrés par nom et la réparation groupée existante des services en échec. Le module admin 0.4.1 ajoute les 80 dernières lignes du journal par unité et le pilotage de `cron`, `bluetooth`, `systemd-timesyncd` et `rsp-app-*.service`. Les actions individuelles proposées sont démarrer, arrêter, redémarrer, activer ou désactiver au démarrage. Le module permet aussi de créer des agents limités à `rsp status --json` sur le réseau local, avec une clé par agent. La création du compte seul ne donne aucun accès. Installer une clé valide provoque une vérification de la configuration puis un rechargement de SSH.

**Migration unique 0.4.1 + 0.4.2.** Arrêter le Pi, monter sa partition racine ext4 sous Linux et vérifier le point de montage. Depuis le projet, lancer `sudo bash migrate-042.sh /mnt/rosplus-root` en adaptant le chemin. Le script vérifie les fichiers signés dans `dist/0.4.2` avec la première clé Ed25519 de la carte et sauvegarde les fichiers remplacés dans `/var/lib/rosplus-before-042`. Il installe le bureau, le programme de connexion, le module admin, le gestionnaire des mises à jour et les unités. Démonter avant de remettre la carte. Ne pas lancer séparément la migration 0.4.1. La sauvegarde initiale sur la carte est distincte des sauvegardes SSH.

**Alertes.** Le fichier privé `~/.rsp-alerts.json` contient l’URL en clair avec des permissions 0600. Le surveillant se lance à l’activation ou à la connexion au bureau si activé, et au démarrage après migration. Il relit la configuration toutes les 30 secondes. Aucun envoi par défaut. Les POST JSON contiennent `source`, `event`, `state` et `value`. Les seuils CPU et RAM exigent quatre mesures, disque et trafic deux. Les échecs SSH et redémarrages systemd nécessitent le module admin et sont comptés sur cinq minutes. Le trafic entrant mesure une anomalie possible. Le système envoie une notification de retour à la normale, avec reprises espacées en cas d’erreur. L’état des reprises est en mémoire, sans file persistante.

La connexion SSH ouvre directement le bureau ROSPlus. Le programme de connexion Rust `rsp-login` lance `rsp` en mode interactif. Les commandes SSH non interactives restent limitées aux opérations ROSPlus. Le bureau s'arrête à la déconnexion. L'application Terminal ouvre un vrai Bash avec les droits du compte connecté. Toute personne qui possède la clé de l'administrateur peut utiliser ce terminal. Ne pas partager cette clé avec les agents.

Prototype de démarrage autonome sur microSD. Il utilise Linux ARM64 6.12.123 personnalisé, Debian 12 minbase avec APT, systemd, un programme d'initialisation Rust ponctuel, wpa_supplicant, DHCP, mDNS et OpenSSH. Le noyau est dédié à cette étape. USB, IPv6, Docker, le pare-feu administrable et le VPN ne sont pas inclus dans cette version. Les mises à jour APT ne remplacent ni le noyau personnalisé ni le firmware de démarrage.

## Démarrer avec la carte préparée

1. Pi hors tension, insérer la microSD et brancher l'alimentation. Attendre deux à trois minutes pour le premier démarrage.
2. Depuis le PC Windows sur le même réseau, lancer la commande ci-dessous. La clé SSH permet aussi de signer les mises à jour. Garder sa partie privée dans le profil Windows.

```powershell
ssh -i "$HOME\.ssh\rsos_pi4" adminpi@rustserver.local
```

3. Si le nom ne fonctionne pas, trouver le bail DHCP de rustserver dans le routeur puis remplacer le nom par l'adresse IPv4. SSH accepte les clés Ed25519 depuis les plages IPv4 privées 10/8, 172.16/12 et 192.168/16 ainsi que la boucle locale. Vérifier que le réseau Wi-Fi autorise les échanges entre appareils.
4. Utiliser de préférence Windows Terminal, en 100 colonnes × 28 lignes ou plus. La taille minimale est 54 × 15. Les événements souris dépendent du terminal client.

## Utiliser le bureau

La barre d'état reste au bord supérieur, sauf lorsque les applications sont en haut. Elle passe alors en bas. Les fenêtres conservent leur taille quand le contenu change. Utiliser le clic droit sur le titre puis **Adapter au contenu** pour ajuster une fois la fenêtre. Dans **Maintenance**, Échap ou le titre du rapport ramène au menu.

Pour créer une fenêtre ou réutiliser une commande RSP, consulter le [guide de contribution](CONTRIBUTING.md).

Cliquer sur une application ou utiliser les touches du bureau. **1** ouvre Terminal, **2** Fichiers, **3** Moniteur, **4** Réseau, **5** Journaux, **6** Maintenance et **7** Réglages. Cliquer sur l'heure pour ouvrir le calendrier ou sur l'indicateur réseau pour consulter les débits, l'adresse IP et le signal Wi-Fi.

| Geste ou touche | Fonction |
|---|---|
| Glisser une icône ou un widget | Déplacer et mémoriser la position |
| Glisser le titre | Déplacer, ancrer sur les côtés ou dans les coins, agrandir en haut |
| Double-clic sur le titre ou bouton vert | Agrandir ou restaurer |
| Glisser le coin inférieur droit | Redimensionner |
| Bouton rouge, jaune | Fermer, réduire |
| Clic droit | Menu de fenêtre ou profil sur le bureau |
| F1, F2, F3 | Aide, nouveau terminal, recherche d'applications |
| F4, F5, F6 | Fermer, montrer le bureau, changer de fenêtre |
| F7, F8, F9 | Mosaïque, réduire, agrandir |
| F10 | Activer ou désactiver la capture de souris |
| F12 | Déconnexion, avec confirmation si des fenêtres sont ouvertes |

**Profil** affiche le compte, son UID, ses groupes et les droits vérifiables sur quatre commandes de maintenance. **/** ouvre la recherche depuis le bureau. Saisir quelques lettres, utiliser les flèches et valider avec Entrée. La barre ne liste que les fenêtres ouvertes. L'en-tête indique le nom d'hôte, la durée depuis le démarrage et la température de la puce du Pi.

Dans **Réglages**, cliquer sur la valeur ou utiliser les flèches. Les préférences et positions sont enregistrées dans `~/.rosplus.json`. Régler séparément les unités de RAM et de stockage, le disque libre ou utilisé, l'ancrage, les icônes et les astuces. **Disposition** réinitialise les positions. Un décalage UTC fixe ne s'ajuste pas au changement d'heure.

Dans **URL image**, coller un lien HTTPS direct vers un PNG, JPEG ou WebP et valider avec Entrée. Garder Réglages ouvert pendant le chargement. Limites de 8 Mio téléchargés, 8192 pixels par côté et 64 Mio de budget de décodage. Le traitement peut provoquer un pic de RAM. Le bureau conserve une miniature locale de 1280 × 720 au maximum dans `~/.rosplus-wall.rgb` et oublie l'URL. **Source** alterne entre l'image et les montagnes.

**Qualité** va de 1 à 10. Les niveaux 1 à 5 réduisent progressivement la taille des pixels. Les niveaux 6 et 7 échantillonnent quatre points par cellule et les représentent avec deux couleurs. Le niveau 6 choisit des demi-blocs horizontaux ou verticaux. Le niveau 7 ajoute les quarts de bloc et les diagonales. Les niveaux 8, 9 et 10 visent respectivement 854 × 480, 1024 × 576 et 1280 × 720 pour une image personnalisée en 256 couleurs. Si le terminal ne signale pas SIXEL et la taille des cellules, le bureau utilise le rendu 7. Pour retrouver les détails d’une ancienne image, coller à nouveau son URL.

Dans **Terminal**, la molette fait défiler les 1 000 dernières lignes. Glisser sur le texte le copie dans le presse-papiers interne, puis utiliser **Alt+V** ou le bouton central pour le coller. Pour sélectionner avec le terminal du PC, désactiver la capture avec F10. Les raccourcis de fenêtre restent réservés au bureau. `exit` quitte Bash et ferme sa fenêtre. **q** ferme une application hors saisie ou déconnecte le bureau. Une session minimisée continue de fonctionner. La fermeture ou la déconnexion peut interrompre les programmes actifs. Limite de 12 fenêtres.

Dans **Fichiers**, utiliser **Alt+←/→** pour l’historique, **Retour arrière** pour remonter, **Ctrl+L** pour saisir un chemin, **/** pour filtrer, **h** pour les fichiers cachés, **s** pour le tri et **r** pour actualiser. Un clic sélectionne. Double-clic, clic droit ou **Entrée** sur un fichier affiche **Ouvrir avec**.

- **c** ouvre un aperçu avec `cat` (256 Kio maximum). **Échap** revient à la liste.
- **n** ouvre GNU Nano dans une fenêtre du bureau (texte jusqu’à 8 Mio). **Ctrl+O**, puis **Entrée** enregistre. **Ctrl+X** ferme Nano. Sur une ancienne installation, Nano doit être disponible dans `/usr/bin/nano` ou `~/.local/bin/nano`.

Dans Moniteur, **/** filtre les processus et **s** change le tri. Dans Maintenance, les actions sensibles demandent confirmation.

Dans Bash, `rsp` seul rappelle que le bureau est ouvert. `rsp --help`, `rsp -h` et `rsp help` affichent les commandes. F1 reste réservé à l’aide du bureau. Sur un ancien programme de connexion, utiliser `rsp help` pour obtenir l’aide à distance depuis PowerShell.

## Commandes depuis PowerShell

```powershell
$pi = @('-i', "$HOME\.ssh\rsos_pi4", 'adminpi@rustserver.local')
ssh @pi rsp status
ssh @pi rsp status --json | ConvertFrom-Json
ssh @pi rsp doctor
ssh @pi rsp logs
ssh @pi rsp repair
```

Le diagnostic vérifie le stockage, les interfaces, les services et la configuration SSH. La réparation relance uniquement les unités surveillées en état d'échec. Le journal présente les avertissements du démarrage courant. Les commandes `rsp reboot --confirm` et `rsp poweroff --confirm` redémarrent ou éteignent le Pi. Le JSON exprime les tailles en octets et les débits en octets par seconde. La mémoire utilisée correspond à MemTotal moins MemAvailable. Les RSS des processus incluent des pages partagées.

### Mises à jour signées par SSH après la migration

Le PC prépare et signe les paquets. La commande de vérification inspecte le paquet transféré sur le Pi. Il n'y a aucun serveur de publication à maintenir. La version doit être supérieure à celle installée, au format X.Y.Z. Le transport et la signature couvrent le manifeste JSON et tous les fichiers, dans la limite de 128 Mio.

Depuis PowerShell, `./update-rsp.ps1 -Binary .\dist\rsp` prend la version dans Cargo.toml, transfère le bureau, l'installe et vérifie une seconde connexion SSH avec le statut JSON avant confirmation. Ajouter `-StageOnly` pour valider manuellement. Le programme de connexion délègue directement les commandes de secours au binaire stable `rsp-system`.

Exemple pour une future version avec plusieurs fichiers dans un dossier dédié, après définition de `$pi` ci-dessus.

```powershell
./send-system.ps1 -Directory .\release -Version 0.4.3
ssh @pi rsp update --check
ssh @pi rsp update
ssh @pi rsp status --json
# Après validation du système
ssh @pi rsp confirm
ssh @pi rsp update --history
```

L'app **Mises à jour** propose les mêmes actions. Les opérations sensibles passent par une confirmation dans le bureau. Après installation, confirmer **dans les cinq minutes**. Le minuteur systemd restaure les fichiers en l'absence de confirmation. `rsp rollback` restaure manuellement la dernière sauvegarde une seule fois. Les services en cours peuvent nécessiter un redémarrage pour prendre en compte les fichiers remplacés. L'historique utilise les secondes Unix.

Le dossier accepte `rsp`, `rsp-admin`, `rsp-manage`, `rsp-watch@.service`, les unités `rsp-app-*.service` et les fichiers simples de `config/` destinés à `/etc/rosplus/config/`. Le paramètre `-Packages @('nano')` permet de demander des installations APT supplémentaires. Les paquets ajoutés restent installés après restauration. Le programme de connexion, le gestionnaire de secours, ses signataires et son minuteur restent en dehors des mises à jour ordinaires.

Pour un noyau, fournir `-Kernel` avec une version Linux inédite, `Image`, `board.dtb` et le contenu de son dossier de modules dans `modules/`, avec modules.dep et brcmfmac. Après `rsp update`, utiliser `rsp update --boot` puis vérifier le noyau par SSH et exécuter `rsp confirm`. Le démarrage d'essai utilise [tryboot de Raspberry Pi](https://www.raspberrypi.com/documentation/computers/raspberry-pi.html) et [systemctl reboot](https://manpages.debian.org/bookworm/systemd/systemctl.1.en.html). Si le démarrage se bloque avant systemd, un cycle d'alimentation peut être nécessaire. Tester la compatibilité du firmware avant une mise à jour du noyau à distance.

## Nouvelle installation

Écrire l'image brute `dist/ROSPlus.img` sur la carte avec un outil de flashage sans personnalisation supplémentaire. Le flashage remplace les partitions existantes. Windows ne monte que la partition FAT RSOSBOOT. **Refuser tout formatage proposé pour la partition Linux.** Au premier démarrage, le service rosplus-grow vérifie le format de la carte puis étend la partition racine et ext4 sur l'espace libre contigu.

Copier `rsos.example.toml` vers `rsos.toml` sur RSOSBOOT. Renseigner le pays, le SSID, le mot de passe WPA2 personnel (8 à 63 octets) et la clé publique Ed25519 complète. Enregistrer en UTF-8. WPA3 exclusif et Wi-Fi entreprise ne sont pas pris en charge. Le fichier exemple seul ne permet aucune connexion.

Le premier démarrage configure le compte, dérive la PSK Wi-Fi, génère les clés d'hôte et attend une IPv4 et un service SSH actif. L'initialisation réussie supprime le TOML de la partition FAT. Cette suppression ne garantit pas un effacement physique. Conserver la carte en lieu sûr. L'image générique ne contient ni identifiants Wi-Fi ni clés personnelles.

Si le Pi reste absent du routeur, vérifier `rsos-status.txt` sur la partition FAT après mise hors tension. Tant que l'initialisation est incomplète, corriger `rsos.toml` en conservant le même utilisateur. Après réussite, le fichier TOML est ignoré. En cas de perte du Wi-Fi, la récupération nécessite actuellement un accès hors ligne à la carte depuis Linux.

## Reconstruction sous Ubuntu 24.04 dans WSL 2

Installer Rust via rustup et préparer la cible musl. Les scripts utilisent le répertoire Linux de WSL. L'espace de compilation doit être sur ext4 avec prise en charge des fichiers spéciaux et de binfmt ARM64.

```sh
sudo apt-get update
sudo apt-get install --no-install-recommends build-essential curl flex bison bc libssl-dev libelf-dev binutils-aarch64-linux-gnu cpp-13-aarch64-linux-gnu libgcc-13-dev-arm64-cross libc6-dev-arm64-cross debootstrap debian-archive-keyring qemu-user-static qemu-system-arm cpio dosfstools mtools e2fsprogs fdisk kmod openssh-client xz-utils
rustup target add aarch64-unknown-linux-musl
bash build.sh
```

Le script ne touche à aucun disque physique. Les versions des paquets Debian évoluent avec les dépôts. Le noyau, le firmware et les dépendances Rust sont épinglés. Le test QEMU utilise une racine en mémoire avec des identifiants fictifs et SSH en boucle locale. Il ne reproduit ni la radio du Pi 4 ni sa consommation mémoire.

Le [code source du noyau Raspberry Pi](https://github.com/raspberrypi/linux/tree/db05c4420caaaac9346a91f9f7380fc96ed0a62d) et sa configuration dans `kernel.sh` permettent de reconstruire le noyau. Voir aussi `LICENCE.broadcom` sur la partition FAT et les licences des paquets dans `/usr/share/doc`.
