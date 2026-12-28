<!-- REMPLACÉ par ../../home-texts/first-steps.fr.md : ne pas publier.
     Page 5 de plan.md, en français. Mêmes faits que ../en/first-steps.md.
     À essayer avant de publier : ../to-try.md -->

# Premiers pas

À la fin de cette page, volee est installé, vous l'avez vu tourner avec des agents
inventés, et il connaît vos sessions Claude Code. Chaque étape s'annule.

## 1. Ce qu'il vous faut

- macOS, ou un Linux avec glibc 2.35 ou plus récent (Ubuntu 22.04, Debian 12).
- Claude Code 2.1.330 ou plus récent. Pour voir votre version : `claude --version`.
- git. volee est écrit pour la version 2.40 ou plus récente.
- Pour fusionner sur GitHub : sa commande `gh`, connectée à votre compte. Sans
  elle, volee fusionne sur votre machine.

Pas de compte à ouvrir, pas de clé, et pas besoin d'un outil comme tmux. volee est
gratuit et ouvert : [son code](https://github.com/volee-org/volee), sous licence MIT ou
Apache 2.0.

## 2. Installer

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/volee-org/volee/releases/latest/download/volee-cli-installer.sh | sh
```

Vous préférez le lire avant ? Remplacez le `sh` de la fin par `less`.

**Ce que fait le script**

1. Il télécharge la version de volee faite pour votre système, depuis GitHub.
2. Il vérifie que le fichier correspond à l'empreinte SHA-256 inscrite dans le
   script. Si la commande `sha256sum` manque sur votre machine, il saute cette
   étape et le dit.
3. Il pose un seul programme, `volee`, dans `~/.local/bin` (ou dans
   `$XDG_BIN_HOME`, si vous l'avez défini).
4. Il note ce qu'il a installé dans `~/.config/volee-cli`.
5. Si `~/.local/bin` n'est pas dans votre `PATH`, il ajoute une ligne aux fichiers
   de votre shell. Pour l'éviter, écrivez `VOLEE_CLI_NO_MODIFY_PATH=1` devant le
   dernier `sh`.

Il ne demande pas de mot de passe administrateur, ne démarre rien et ne touche pas
à Claude Code. L'empreinte repère un téléchargement abîmé. Elle ne repérerait pas
une version falsifiée : le script et le programme viennent du même endroit.

**Vous verrez** `Type volee to start`. Ensuite, dans un nouveau terminal :

```sh
volee --version
```

Si la commande est introuvable, c'est que `~/.local/bin` n'est pas encore dans
votre `PATH`.

## 3. Regarder, sans rien risquer

```sh
volee demo
```

**Vous verrez** une équipe d'agents inventés : certains travaillent, d'autres
vous attendent. Répondez-leur, ouvrez-les, fusionnez leur travail : rien de tout
cela n'existe. La démo ne lance aucun agent, ne contacte personne et ne coûte
rien. `q` pour sortir.

L'interface de volee est en anglais.

## 4. Relier Claude Code

Pour que volee voie une demande, il faut que Claude Code la lui signale. Ses
réglages ont une place pour cela : les « hooks ». Regardez d'abord ce qui serait
écrit, sans rien écrire :

```sh
volee agents setup --dry-run
```

Puis écrivez-le :

```sh
volee agents setup
```

volee ajoute ses propres lignes dans `~/.claude/settings.json` et laisse les autres
telles quelles. Il ne fait pas de copie de secours ; pour en avoir une, copiez d'abord
le fichier : `cp ~/.claude/settings.json ~/.claude/settings.json.bak`. Les sessions déjà
ouvertes sont reliées à leur prochain tour : rien à relancer.

**Pas prêt à relier tout votre compte ?** Reliez un seul projet, depuis son dossier. Les
lignes vont alors dans le fichier `.claude/settings.local.json` de ce projet :

```sh
volee agents setup --project .
```

**Et si volee ne tourne pas, ou tombe en panne ?** Claude Code fonctionne comme si volee
n'existait pas : il pose ses questions dans son propre terminal.

```sh
volee agents status
```

**Vous verrez** une ligne qui commence par `claude: found, current`.

Pour revenir en arrière, à tout moment : `volee agents remove` (avec `--project .` pour
un seul projet).

## 5. Claude Code va-t-il vous demander quelque chose ?

Cela dépend de son mode de permission. En mode `auto`, que beaucoup utilisent, Claude
Code répond lui-même à ses demandes d'autorisation, et volee n'en a aucune à vous
montrer. Pour en voir arriver une,
ouvrez une session dans un mode qui demande :

```sh
claude --permission-mode default
```

## 6. Ouvrir volee

```sh
volee
```

> **À ÉCRIRE AVEC LA 0.30.0.** Cette version change l'écran. La suite montrera la
> première ouverture, votre premier agent et votre première réponse.

## Si vous vous arrêtez là

[Tout enlever](security.md#tout-enlever) : quelques commandes, et la liste de ce
qui reste.
