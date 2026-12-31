# ROSPlus sur Raspberry Pi 4 de 4 Go

## 0.4.2 — mises à jour

La migration unique inclut le module admin 0.4.1 et le gestionnaire de paquets ROSPlus signé. La migration et le cycle de restauration ont été répétés sur ext4 sous WSL. À vérifier sur le Pi après installation de la carte — connexion SSH, disponibilité de la minuterie, gestion des services et alertes, puis démarrage d’essai lors du prochain changement de noyau.

## 0.4.1 — administration du Pi

Le bureau fournit Fichiers avec cat et Nano, le fond SIXEL facultatif, le Moniteur par cœur et processus, Services, Comptes et Alertes. Sur le Pi initial, le module privilégié reste à migrer sur la microSD pour le contrôle individuel des services, les agents SSH et les compteurs du journal. Vérifier après migration le démarrage des alertes, la connexion d’un agent de test, sa révocation et un cycle sur une unité de test. Le rôle agent est limité au statut JSON. Les autorisations par projet restent dans les lots de déploiement.

## Objectif

**Plafond de 100 Mo de RAM (100 000 000 octets, environ 95,4 Mio) pour le système complet, pics compris.** Inclure noyau, services réseau, administration, sessions SSH, console, supervision, outils de déploiement et tout moteur de conteneurs, proxy ou tunnel actif sur le Pi. Seules les applications hébergées et leurs données sont hors budget. Comptabiliser à part la mémoire réservée au matériel.

Le Pi testé est un 4B révision 1.5 (c03115), 4 Go. Conserver la cible de 60 Mo pour la base et le plafond de 100 Mo pour laisser le plus de mémoire possible aux applications.

Premières mesures sur le Pi avec 6.12.123-rsos, sans Docker, sans swap, peu après le premier démarrage. MemTotal moins MemAvailable donne 97,2 à 98,0 Mo sans connexion SSH active et environ 103 à 105 Mo avec SSH. Linux estime environ 3,93 Go disponibles au repos. Le Wi-Fi, le nom rustserver.local et SSH par clé fonctionnent. Le plafond est dépassé en SSH et le pic au démarrage reste inconnu. Refaire les essais stabilisés avant et après optimisation. Évaluer en priorité le démarrage à la demande de services, sans compromettre l’accès distant ni réduire les réserves du noyau pour améliorer le chiffre affiché.

### ROSPlus 0.3 — bureau SSH

Ratatui et Crossterm gèrent les fenêtres, la souris et les raccourcis dans la session SSH. Chaque terminal dispose d'un pseudo-terminal Linux indépendant et d'un émulateur VT100. Les préférences restent dans le profil utilisateur. Le bureau ne démarre aucun service permanent. La clé administrateur donne accès à Bash via Terminal. Les futurs comptes d'agents devront avoir des autorisations et des clés distinctes avant toute ouverture à d'autres utilisateurs.

Le Pi 4 a affiché environ 1,1 Mo de RSS pour le bureau en 80 × 24 et 3,4 Mo de RSS supplémentaires pour Bash. Ces valeurs incluent des pages partagées. Le coût dépend des dimensions des fenêtres, de l'historique et des programmes lancés. Le budget système de 60 Mo reste ouvert.

### Historique de ROSPlus 0.2

La racine utilise toute la carte, avec 120,1 Go disponibles après redémarrage. Les connexions SSH démarrent rsp-login, qui ouvre le dashboard ou accepte une commande ROSPlus. Les actions de maintenance couvrent le diagnostic, les journaux, la relance des services en échec, le redémarrage et l’arrêt. La mise à jour signée et le retour arrière concernent le dashboard. Les mesures en SSH varient entre 101 et 105 Mo malgré la suppression du gestionnaire systemd par utilisateur et de la console physique. La prochaine priorité est de profiler la consommation au repos et de prévoir les mises à jour système avant Docker.

1. **Utiliser la capacité de la microSD.** La version 0.1 ne réserve que 1,5 Gio à la racine sur une carte de 128 Go. Sauvegarder les données et la table de partitions avant une migration. Vérifier que la racine ext4 est la dernière partition et que l'espace libre est contigu. Étendre la partition puis ext4 en conservant son début, son identifiant et la partition de démarrage. Pour les nouvelles images, automatiser cette opération au premier démarrage et la rendre réexécutable sans perte.
2. **Valider sur le Pi.** Comparer `lsblk -b` et `df -hT /` avant et après, puis vérifier le retour du Wi-Fi et de SSH après redémarrage. Mesurer la RAM stabilisée sans session, avec SSH puis pendant une mise à jour. Garder les résultats par version.
3. **Livrer la première commande.** Développer `rsp status` avec sortie texte et JSON, puis une vue Ratatui à la demande. Afficher CPU, RAM disponible, température, stockage et réseau. Mesurer le coût de la console et vérifier que sa fermeture libère les ressources avant d'ajouter des services permanents.

### Priorités du premier prototype

1. Démarrer sur microSD avec le noyau, init, Wi-Fi et SSH sans écran, clavier ni Ethernet. Viser 60 Mo à cette étape pour laisser 40 Mo aux fonctions supplémentaires et aux pics. Ce découpage sert à guider les essais.
2. Ajouter WireGuard, pare-feu, DNS et alertes. Sur le Pi, garder un collecteur minimal et exécuter les commandes à la demande. Afficher de préférence la TUI sur le PC via SSH. Mesurer aussi la TUI locale avant de l'activer par défaut.
3. Tester Docker et Traefik dès le premier lot avant de développer leur intégration. Si le plafond est dépassé, proposer des services natifs supervisés par systemd et un proxy léger à mesurer. Ce mode nécessite des binaires ARM64 et ne fournit pas la compatibilité Compose. Garder les fonctions Docker prévues ci-dessous comme profil optionnel sous réserve de mesure.
4. Gérer le DNS Cloudflare à la demande. Si cloudflared ou Traefik dépasse le budget, envisager de les déplacer sur une autre machine disponible en permanence, reliée au Pi par WireGuard. Sans cette machine, différer les fonctions incompatibles. Ne pas rendre l'administration dépendante d'un PC allumé.

Depuis une session SSH, déployer une image ARM64, lui donner un nom HTTPS, choisir qui peut y accéder et voir son coût en mémoire. Toutes les opérations courantes doivent aussi fonctionner en ligne de commande, sans interface interactive.

Hypothèses de départ à vérifier sur place

- Un seul Pi, quelques petites applications, un domaine dont la zone DNS est chez Cloudflare.
- Les agents s'exécutent ailleurs et se connectent au Pi. Tout agent résident doit entrer dans le budget mémoire.
- Vérifier dès le début si un client externe peut joindre le port UDP de WireGuard. En cas de CGNAT sans IPv6 accessible, prévoir un relais WireGuard sur un serveur joignable ou un réseau maillé. Le tunnel web public ne résout pas ce problème.

## Premier démarrage autonome sur microSD

Disponible depuis la version 0.1. Depuis Windows, flasher l'image puis copier [rsos.example.toml](rsos.example.toml) sous le nom rsos.toml à la racine de la partition FAT visible, à côté de config.txt. Renseigner le pays réel, le SSID, le mot de passe Wi-Fi et la clé SSH publique du PC. Garder config.txt pour le firmware. Le fichier TOML sera interprété par ROSPlus après le lancement de Linux.

1. Inclure les pilotes SD et Wi-Fi du Pi 4, le firmware brcmfmac adapté, les données réglementaires, wpa_supplicant, DHCP, mDNS et OpenSSH. Aucun téléchargement ne doit être requis pour la première connexion.
2. Au premier démarrage, lancer un programme Rust ponctuel avant le réseau et SSH. Valider le fichier complet, refuser les exemples et les clés invalides. Écrire les réglages de façon atomique sans exécuter les valeurs comme des commandes. Créer le compte administrateur, installer sa clé publique et générer des clés d'hôte propres au Pi. Interdire les mots de passe SSH et la connexion root dès le départ.
3. Conserver les paramètres Wi-Fi dans un fichier réservé à root (0600) sur ext4. Connecter le Pi au Wi-Fi, obtenir une adresse par DHCP, annoncer rustserver.local par mDNS et autoriser SSH depuis le sous-réseau local de confiance. Ne pas attendre WireGuard pour le premier accès. Réessayer si le routeur démarre tard.
4. Après validation du réseau et du service SSH, marquer l'initialisation terminée sur ext4 et retirer rsos.toml de la partition FAT. Ne jamais rejouer la création du compte après initialisation. Une suppression sur mémoire flash ne garantit pas l'effacement physique. La carte reste sensible. Aucun secret dans les journaux, le dépôt ou l'image générique.
5. Avant la première connexion réussie, si la configuration échoue, laisser un diagnostic sans secret dans rsos-status.txt sur la partition FAT. Permettre une correction depuis le PC puis un nouvel essai après remise sous tension. Ne jamais ouvrir un réseau Wi-Fi de secours ou un compte par défaut.

**Test d'acceptation** — Insérer la microSD et brancher uniquement l'alimentation. Sur le même réseau local sans isolation des clients, vérifier que `ssh adminpi@rustserver.local` fonctionne par clé. Si mDNS est indisponible, utiliser l'IP du bail DHCP du routeur. Refaire le test après redémarrage sans rsos.toml, vérifier que la clé d'hôte reste identique et mesurer le pic mémoire du premier démarrage. Tester également un mauvais mot de passe Wi-Fi puis sa correction depuis le PC.

## Architecture

Construire notre propre image ARM64 depuis un répertoire vide sur un PC Linux ou en CI. Conserver APT pour l'extensibilité. Aucun prérequis Raspberry Pi OS sur la carte.

1. Créer une partition FAT de démarrage et une racine ext4. Assembler le firmware Pi 4, le noyau Linux ARM64, les modules et les fichiers de description matérielle compatibles. Partir de la configuration bcm2711_defconfig. Intégrer les pilotes nécessaires au montage de la racine ou fournir un initramfs. Conserver cgroups, namespaces, seccomp, OverlayFS, bridge, netfilter et WireGuard.
2. Construire la racine avec debootstrap --arch=arm64 --variant=minbase puis ajouter explicitement les paquets nécessaires sans recommandations automatiques. Configurer dépôts signés, mises à jour, montages, récupération hors ligne, réseau, heure et certificats. Générer des clés uniques au premier démarrage.
3. Utiliser systemd comme PID 1 pour la première mesure avec uniquement les unités nécessaires. Activer le Wi-Fi dès le premier démarrage. Ethernet reste facultatif. Mesurer avant de remplacer un composant. Réserver les interpréteurs système aux scripts internes. Les connexions passent par ROSPlus.
4. Versionner la recette de l'image, le manifeste des paquets et la configuration du noyau. Livrer les outils Rust en paquet Debian. Prévoir séparément les correctifs du noyau et du firmware si assemblés hors APT, avec une version de secours testée.

Option sans APT sur l'hôte si cette exigence change — Buildroot, BusyBox et outils Rust, applications additionnelles en conteneurs ou reconstruction de l'image. Comparer à services identiques avant de retenir cette option.

### Protocole mémoire avant le développement de la console

Sur trois démarrages, enregistrer le maximum observé, dès que la mesure est possible, puis au repos, en SSH, en trafic VPN et HTTPS, pendant un déploiement et une mise à jour APT. Tester sans swap pour le diagnostic. Relever les pics des cgroups système et applicatifs, la pression mémoire et les événements OOM. Commencer sans application, puis refaire les essais avec une charge représentative.

MemTotal moins MemAvailable donne un indicateur global approximatif. MemTotal exclut entre autres le code du noyau et MemAvailable est une estimation. Relever aussi les réservations du démarrage et distinguer matériel et noyau. Les cgroups aident à attribuer les coûts sans additionner deux fois la même mémoire. Documenter les coûts partagés et les périodes non mesurées. Un dépassement invalide le profil. Un pic observé sous le seuil ne garantit pas une limite absolue en toute circonstance. Voir la [documentation Linux de /proc](https://docs.kernel.org/filesystems/proc.html).

| Étape cumulative | Décision |
|---|---|
| Noyau, init, réseau et SSH | Cible intermédiaire de 60 Mo. Identifier les principaux consommateurs si dépassement. |
| Ajouter UFW, WireGuard et DNS | Vérifier le surcoût au repos puis en trafic. |
| Ajouter Docker et containerd, puis Traefik, puis cloudflared séparément | Mesurer chaque delta. Garder cloudflared arrêté sans app publique. Si le coût est excessif, comparer un déploiement natif systemd pour les petites apps. |
| Ajouter rosplusd puis ouvrir et fermer la console | Viser moins de 15 Mio supplémentaires pour le service Rust au repos. Vérifier que la console ne laisse aucun processus. |
| Déployer une vraie application | Vérifier les pics, la marge et les temps de réponse avant de choisir le nombre de réplicas. |

- **rsp** utilise Clap pour les commandes et Ratatui avec Crossterm pour le tableau de bord. Les deux appellent les mêmes opérations. Sortie JSON versionnée pour les agents, codes de retour stables et aucune invite en mode automatisé.
- **rosplusd** collecte les métriques, évalue les alertes et traite les demandes locales via un socket Unix. Identifier l'appelant par les identifiants du noyau. Vérifier le rôle et le projet à chaque opération. Aucun port d'administration HTTP.
- **Opérations privilégiées** via un exécutable restreint, activé à la demande. Valider les paramètres et les droits avant exécution. Interdire les commandes shell libres et les fichiers Compose arbitraires aux agents. Générer la configuration depuis un modèle contrôlé. Journaliser acteur, action, cible et résultat sans valeurs sensibles.
- **État** dans des fichiers TOML par projet et environnement, modifiables par l'administrateur. SQLite pour l'historique des déploiements et la file bornée de notifications. Garder les mesures récentes en mémoire. Les secrets sont des références vers des fichiers à accès restreint, montés seulement dans les services concernés. Exclure les valeurs des journaux, exports et aperçus.

## Parcours cible

Exemple de commandes à implémenter

```sh
rsp
rsp status --json
rsp vpn add portable
rsp app plan boutique/prod/api
rsp app deploy boutique/prod/api
rsp app logs boutique/prod/api
rsp app rollback boutique/prod/api
```

Exemple de manifeste proposé pour boutique/prod/api

```toml
image = "registry.example.com/boutique/api:1.2.0"
port = 8080
memory_mib = 96
cpu = 0.5
replicas = 1
health_path = "/health"
hostname = "api.prive.example.com"
access = "vpn"

[env]
LOG_LEVEL = "info"

[secrets]
DB_PASSWORD = "boutique/prod/db-password"
```

La limite de 96 Mio illustre le format. Mesurer le pic de l'application sous charge avant de choisir sa limite. Enregistrer le digest réellement déployé. Conserver la version précédente et signaler qu'un retour d'image ne restaure ni les données ni une migration de base.

## Réseau

| Accès | Résolution et trajet |
|---|---|
| Interne | Réseau Docker du projet et de l'environnement, sans route Traefik |
| VPN par défaut pour une app web | DNS privé fourni aux pairs WireGuard → IP VPN du Pi → entrée HTTPS privée de Traefik → service |
| Public sur décision explicite | DNS Cloudflare → Cloudflare Tunnel → entrée locale dédiée de Traefik → service |

Exécuter Traefik et cloudflared sur l'hôte. Générer les routes Traefik par fichiers, sans lui donner le socket Docker. Publier les ports des services web uniquement sur la boucle locale avec Docker à jour. Aucun port publié pour les bases. Affecter explicitement chaque route à une seule entrée. Refuser toute route ambiguë. Restreindre l'entrée privée et le DNS privé à wg0 avec le pare-feu. Utiliser dnsmasq comme résolveur privé. Prévoir le démarrage de WireGuard avant les services liés à son adresse.

Le tunnel ne cible que l'entrée publique locale. Gérer les enregistrements publics via l'API Cloudflare avec un jeton limité à la zone. Pour les noms privés, utiliser ACME DNS-01 avec un domaine contrôlé. Un certificat générique évite de publier chaque nom privé dans les journaux de transparence. Vérifier le renouvellement. Ne jamais déduire les droits d'accès de la seule présence d'un nom DNS.

Lors du passage public → VPN, retirer d'abord la route publique, vérifier son absence, puis supprimer la publication Cloudflare et activer la route privée. Si une étape échoue, garder l'accès public fermé et indiquer les opérations restantes.

## Explorateur de bases de données dans le terminal

Depuis une session SSH sur le Pi, ouvrir « Bases de données » dans le tableau de bord ou lancer `rsp db`. Le client Rust s'exécute uniquement pendant la session. Il se connecte à une base existante sans ouvrir de port d'administration supplémentaire.

- **Connexion PostgreSQL** — Choisir le projet, l'environnement et la base. Accepter un socket Unix ou une adresse locale avec port et utilisateur. Pour un conteneur, utiliser un accès local dédié. Demander le mot de passe en saisie masquée ou utiliser une référence de secret. Ne jamais le conserver dans l'historique.
- **Navigation** — Arborescence des schémas, tables et vues à gauche. À droite, afficher les colonnes, types, clés, index et données en grille. Prévoir tri, filtres, défilement horizontal, distinction entre NULL et chaîne vide et affichage détaillé d'une cellule.
- **Requêtes** — Éditeur SQL multiligne, durée, erreurs et résultats paginés. Commencer avec un rôle PostgreSQL en lecture seule. Limiter la durée et la taille des résultats, permettre l'annulation et libérer la connexion à la fermeture.
- **Autres moteurs** — Partager l'interface et définir un adaptateur par moteur pour la connexion, le catalogue, les paramètres SQL et la pagination. PostgreSQL en premier, SQLite et MySQL/MariaDB ensuite selon les besoins. Préserver les particularités de chaque dialecte.

**Validation** — Depuis SSH, parcourir une table PostgreSQL d'un million de lignes par pages de 100, filtrer les résultats, annuler une requête et vérifier qu'une écriture échoue avec le rôle de consultation. Mesurer la RAM pendant la navigation et vérifier qu'aucun processus client ne reste après fermeture.

## Charge estimée pour une personne

Estimations initiales pour la variante Docker avec expérience Rust et Linux. Elles excluent la recherche nécessaire pour respecter les 100 Mo et le développement éventuel d'une variante native. Réestimer après le lot 1 avant d'engager les lots suivants.

| Lot | Heures | Résultat vérifiable |
|---|---:|---|
| 1. Image et mesures | 20–48 | Construire une image flashable reproductible, démarrer sur Pi 4, vérifier ARM64, APT, stockage, cgroups mémoire et connectivité UDP. Effectuer les mesures par étapes. |
| 2. Console | 10–18 | Afficher CPU, mémoire disponible, disque, température, réseau et conteneurs dans la TUI et en JSON. Quitter ferme la connexion SSH et restaure le terminal du client. |
| 3. Accès | 10–20 | Créer un compte par personne ou agent, gérer clés SSH, pairs WireGuard et UFW. Tester la révocation et le retour automatique des règles si la nouvelle connexion échoue. |
| 4. Première app privée | 16–34 | Déployer une image via Compose, appliquer des limites, consulter les logs, résoudre un nom privé et valider HTTPS depuis un téléphone en données mobiles avec VPN. Vérifier le refus hors VPN. |
| 5. Projets et déploiements | 30–55 | Isoler test et production, gérer secrets, volumes, contrôles de santé, retour de version et répartition sur plusieurs réplicas si la mémoire suffit. |
| 6. Publication | 15–30 | Automatiser Cloudflare, prévisualiser les changements DNS et tester public → VPN avec ancien nom et adresse connus. |
| 7. Alertes | 15–30 | Tester seuils prolongés, échecs SSH, trafic anormal, notification de résolution et reprise après erreur du webhook. |
| 8. Livraison | 20–45 | Installer le paquet sur carte vierge, redémarrer, mettre à jour et restaurer une sauvegarde chiffrée hors machine sur une autre carte. |
| 9. Explorateur SQL | 20–40 | Livrer le client PostgreSQL en lecture seule et l'interface commune aux futurs adaptateurs. Ce lot peut commencer dès que la console et les accès sont prêts. |
| **Total** | **156–320** | **Dont 56–120 h pour les lots 1 à 4. Les autres moteurs SQL restent hors estimation.** |

Hors estimation, un éventuel relais externe, le support de protocoles TCP arbitraires, un init maison et la maintenance continue. La première version cible les apps HTTP avec HTTPS côté client.

## Critères de validation

- **RAM** — Relever MemAvailable, activité de swap, pression mémoire et événements OOM après démarrage, au repos, sous charge et pendant un redéploiement. Viser initialement 200 Mio disponibles sous charge normale. Ajuster après mesure. Compiler sur un PC ou en CI. Limiter la rotation des logs et éviter les écritures de métriques en continu. Si deux versions ne tiennent pas simultanément, annoncer une courte interruption avant remplacement.
- **Accès** — Prévoir un mode de récupération ROSPlus sans accès à un shell général. Ne limiter SSH au VPN qu'après validation d'une deuxième connexion par clé via WireGuard, avec retour automatique à la règle locale en cas d'échec. Associer aux clés des agents une commande imposée avec restrictions SSH, sans terminal ni redirections. Refuser sudo général et le groupe docker. Un agent autorisé à redémarrer une app de test ne doit pouvoir ni lire ses secrets ni déployer en production.
- **Isolation** — Tester depuis Internet, le LAN et le VPN, en IPv4 et IPv6 si disponibles. Forcer le nom privé dans une requête vers l'entrée publique pour vérifier le refus. Vérifier aussi les ports directs des conteneurs et refaire les tests après redémarrage. Interdire le mode privilégié, le réseau hôte et les montages hôte arbitraires dans les manifestes.
- **Alertes** — Commencer avec moins de 150 Mio disponibles pendant 2 minutes, disque à 85 %, échecs SSH répétés, redémarrages en boucle et pics de trafic. Ajuster les seuils sur les observations. Envoyer uniquement des POST HTTPS, avec délai maximal, reprises espacées, déduplication et message de retour à la normale. Une hausse de trafic est un indice, pas une preuve de DDoS. Un Pi hors ligne ne peut pas envoyer de webhook.

## Références techniques

- [Noyau du Pi](https://www.raspberrypi.com/documentation/computers/linux_kernel.html), [debootstrap](https://manpages.debian.org/trixie/debootstrap/debootstrap.8.en.html), [Buildroot](https://buildroot.org/downloads/manual/manual.html) et [Docker Debian](https://docs.docker.com/engine/install/debian/)
- [Docker et UFW](https://docs.docker.com/engine/network/packet-filtering-firewalls/#docker-and-ufw), [limites de ressources](https://docs.docker.com/engine/containers/resource_constraints/) et [privilèges Docker](https://docs.docker.com/engine/install/linux-postinstall/)
- [Restrictions de clés OpenSSH](https://man.openbsd.org/sshd.8) et [entrées Traefik](https://doc.traefik.io/traefik/reference/install-configuration/entrypoints/)
- [API DNS Cloudflare](https://developers.cloudflare.com/api/dns/records/methods/create/), [cloudflared](https://developers.cloudflare.com/cloudflare-one/networks/connectors/cloudflare-tunnel/private-net/cloudflared/) et [validation DNS-01](https://letsencrypt.org/docs/challenge-types/)
