# Contribuer à ROSPlus

Pour ouvrir un éditeur, une application retourne `Request::Edit(path)` une fois via `take_request()`. Le bureau crée la fenêtre et en gère le focus. Voir `apps/files/` pour la sélection et les contrôles de fichier. Pour recevoir le clic droit dans la zone de contenu, implémenter `context_menu()` et traiter l’événement dans `mouse()`.

Le binaire `src/bin/rsp.rs` fournit le bureau SSH et la CLI. Les chemins ci-dessous partent de `src/bin/rsp/`. Le programme de premier démarrage est dans `src/main.rs`.

| Dossier | Rôle |
|---|---|
| `apps/<nom>/` | Une application, son manifeste et ses modules métier |
| `core/` | Contrats, commandes typées, rapports, listes, préférences et métriques |
| `desktop/` | Focus, ancrage, fenêtres, rendu du bureau, routage des événements |
| `plugins/` | Registre compilé et dialogues partagés |

## Exemple complet de fenêtre Diagnostic

Créer `apps/diagnostic/app.json`. Choisir le prochain numéro libre à la suite des onze apps fournies. Les numéros existants identifient aussi les positions sauvegardées et les raccourcis de 1 à 9, puis 0. Le format actuel réserve 29 emplacements aux apps et trois aux widgets.

```json
{
  "slot": 12,
  "title": "common.diagnostics",
  "keywords": "doctor diagnostic",
  "color": [148, 226, 213],
  "sign": "+",
  "icon": ["╭──────╮", "│  +   │", "╰──────╯"],
  "multiple": false
}
```

Créer `apps/diagnostic/mod.rs`.

```rust
use crate::core::{commands::CommandWindow, operations::Operation};

pub fn launch() -> crate::plugins::Launch {
    Ok(CommandWindow::shortcut(&Operation::Doctor))
}
```

À la compilation, `build.rs` découvre chaque dossier doté d'un manifeste et enregistre sa fabrique. Chaque application est liée au binaire et s'exécute avec ses droits. Vérifier les sources avant de compiler. Déclarer les modules internes avec `mod`, comme `apps/terminal/mod.rs` et `pty.rs`. Viser moins de 400 lignes par fichier.

Pour un menu de commandes, voir `apps/maintenance/mod.rs`. `CommandWindow` gère la sélection, la confirmation, le travail en arrière-plan et la navigation du rapport. Une commande déjà lancée peut continuer après la fermeture de sa fenêtre.

## Application interactive

Pour une liste avec filtre, actions, saisie, confirmation et résultats, implémenter `core::manager::Model` puis appeler `manager::launch::<MonModele>()`. Les opérations de `run` se déroulent hors du rendu. Le bureau soumet les actions de modification à confirmation. Les champs contenant des secrets demandent un masquage explicite. Voir `apps/accounts`, `apps/services` et `apps/alerts`. Pour une commande privilégiée, vérifier à nouveau les arguments dans le module root `rsp-manage`.

- Implémenter `Program::label` et `UiApplication` de `core/program.rs`. Retourner une instance avec `Ok(Box::new(MaVue::default()))` dans `launch`.
- Renvoyer la taille extérieure souhaitée avec `dimensions`, bordure comprise. Adapter `preferred` si la hauteur dépend de la largeur. Le bureau calcule la taille à l'ouverture et lors d'un ajustement explicite. Le contenu doit rester navigable dans une fenêtre de taille fixe.
- Demander la copie via `Request::Copy(String)` pour laisser au bureau la gestion du presse-papiers.
- Dessiner uniquement dans le rectangle reçu par `draw`. Utiliser les données `Status` déjà fournies. Réutiliser `ListState` et `Report` pour les listes et rapports.
- RSP gère le clavier global, les gestes de fenêtre, le presse-papiers interne et le focus. Implémenter uniquement les événements locaux utiles parmi `key`, `mouse` et `paste`. Pendant une saisie, retourner `true` dans `editing` pour recevoir la lettre q.
- Pour une tâche asynchrone, signaler son activité avec `pending` et consulter son résultat sans bloquer dans `poll`. Demander un nouveau rendu avec `Update::Redraw`.

## Dialogues et langues

Utiliser `crate::plugins::popup::Popup` et stocker un `Option<Popup>` dans la vue. Par exemple, préparer un avertissement avec `self.popup = Some(Popup::warning(tr("common.add_a_url_first")))`. Renvoyer `self.popup.take()` dans `take_popup`. Pour `Popup::confirm`, attendre `answer(true)` avant l'action. Le bureau dessine le dialogue, intercepte les entrées et renvoie la réponse à la fenêtre d'origine. Voir `core/commands.rs` et `apps/settings/mod.rs`.

Les JSON sont dans `lib/i18n/` à la racine. Introduire les clés dans `fr.json`, puis les traduire dans `en.json`. Appeler `crate::core::preferences::tr("ma.cle")`. Pour ajouter une langue, créer un autre fichier comme `es.json` avec la clé `language.name`. Recompiler pour la faire apparaître dans Réglages. Les traductions manquantes reprennent le français. Garder les diagnostics externes distincts du message destiné à l'utilisateur.

## Commandes système

`CliApplication` fournit la commande exécutable et la collecte de son résultat. Les variantes de `Operation` partagent des verbes fixes entre la CLI et les vues. Préserver les confirmations et les restrictions SSH. Toute nouvelle opération privilégiée doit aussi être implémentée dans `rsp-admin`. La mise à jour du binaire `rsp` seul conserve le programme de connexion et le programme privilégié déjà installés.

## Vérifier depuis PowerShell

```powershell
wsl bash fmt.sh
wsl bash fmt.sh --check
```

Le script traite également les modules découverts par le registre. Sous Linux ou dans une copie WSL incluant `src/`, `lib/`, `build.rs`, les fichiers Cargo et `rsos.example.toml`, lancer `cargo test --locked`. Vérifier clavier, souris, petites dimensions, redimensionnement, traductions et annulation des actions sensibles.

## Proposer une modification

Ouvrir une branche depuis `main`, puis une pull request vers `main`. Décrire les changements visibles, la validation et les risques de migration. Le dépôt exige le contrôle **ROSPlus CI**, une branche à jour et la résolution des conversations. Les modifications sont fusionnées par squash.

## Publier une version

Seul T1WiLLi peut lancer et approuver la publication. Mettre à jour la version Cargo, Cargo.lock, install-rsp.sh et les notes dans `changelog/vX.Y.Z.md`. Après fusion, partir du commit propre de main. Exécuter `bash build.sh` dans WSL, vérifier l’image et le binaire de `dist/vX.Y.Z/`, puis lancer `.\release.ps1` depuis PowerShell avec GitHub CLI connecté au compte propriétaire et OpenSSH. La clé privée reste locale. Le script signe le paquet et le manifeste, crée un brouillon et lance le workflow Release. Approuver l’environnement release dans Actions. Le workflow vérifie les signatures, les empreintes et le commit avant publication.

Pour vérifier les fichiers téléchargés sous Linux, utiliser le fichier de signataires obtenu depuis une copie de confiance du projet.

```sh
ssh-keygen -Y verify -I rosplus -f .github/release-signers -n rosplus-public-v1 -s SHA256SUMS.sig < SHA256SUMS
sha256sum -c SHA256SUMS
```
