# charasprite registry specification (draft)

How packages are archived, published, found and installed. What a package contains, and the rules for its versions, are in [`format.md`](format.md).

Archives (chapter 2) are implemented in `crates/package`, and `check` and `compat` (chapter 5) in `crates/package-cli`. The rest is not yet. Much of the design comes from the mod registry of [Rune](https://github.com/runeengine/rune). Chapter 10 lists what was taken from it and what differs.

## 1. Overview

| Part | Role |
|---|---|
| Archive | One version of a package in one file |
| Registry | Web server that checks, stores and serves archives. Anyone can host one |
| Index | For each package, its versions with what is needed to choose one |
| Lockfile | The exact packages that a project uses |
| Namespace | Owned by accounts. Only its members can publish in it |

- Reading needs no account. Every change needs an API token.
- A published version is never replaced.
- A registry accepts only packages that pass the validation of `format.md`, with the same code that loads them.
- All packages of a project come from one registry, except local ones (chapter 6). A package can depend only on packages in the same registry.

## 2. Archives

An archive is a gzip-compressed tar with the extension `.charapkg`, such as `alice-winter-clothes-1.2.0.charapkg`. Its paths start at the folder of the package, so `chara-package.yaml` is at the top.

It contains only these files:

- `chara-package.yaml`
- The YAML files and drawings that `format.md` defines in `rigs/`, `views/`, `shapes/`, `components/` and `arts/`
- `README.md` and `LICENSE` at the top, both optional

The tool that makes the archive leaves out every other file, and lists what it left out.

### Making an archive

- Files are sorted by path. Times, owners and the operating system are not recorded, so the same tool makes the same bytes from the same files.
- Files are UTF-8 text with LF line endings. CRLF is converted to LF, so that a checkout on Windows gives the same package.

### Reading an archive

Archives come from anyone. The registry and the installer both refuse one that has any of these:

- An entry that is not a regular file, such as a link or a device
- A path that is absolute, contains `..`, appears twice, or differs from another only in case
- A path longer than 200 bytes, or with a part that Windows reserves, such as `con` or `nul.txt`
- A file not listed above, or one that is not UTF-8 or has a CR
- Data after the last file or after the end of the compressed part, which other tools could read as more files
- More than the limits

| Limit | Value (provisional) |
|---|---|
| Archive | 16 MiB |
| Total after decompression, headers included | 128 MiB |
| Number of files, size of each file, depth of folders | Same as when loading (`limits.rs` of the format crate) |

The total is counted while decompressing, and reading stops as soon as it is exceeded.

### Hashes

There are two, both SHA-256 in 64 lowercase hexadecimal digits.

| Hash | Of | Used for |
|---|---|---|
| `checksum` | The bytes of the archive | Checking a download before it is unpacked |
| `content_hash` | The files in it | Identifying the package in lockfiles, and checking the files in `packages/` |

`content_hash` is the hash of a list with one line per file, sorted by the bytes of the path: the SHA-256 of the file, two spaces, the path with `/`, and a line feed. It does not change if the package is compressed again in another way.

To check a folder, the list is made from the files that an archive of it would contain, with CRLF converted to LF. Git changing the line endings therefore does not count as a change.

## 3. Names and namespaces

IDs have the form given in `format.md`. A registry also requires the following of a new namespace or package:

- 1 to 64 characters, starting and ending with a letter or a digit
- Not a name that Windows reserves
- Not the same as an existing one when `-` and `_` are treated as equal. Packages are compared within their namespace

Namespaces are created on purpose, from the account page or the API. Publishing never creates one, so a typing mistake cannot. A registry can reserve names, such as `charasprite`, and limit how many an account can create.

| Role | Can |
|---|---|
| `publisher` | Publish and yank in the namespace |
| `owner` | The same, and add and remove members |

- A namespace always has at least one owner.
- Roles apply to the whole namespace. There are no owners of single packages.
- Neither a namespace nor a package can be renamed or deleted, and its name is never given to someone else. Otherwise an ID in a character could come to mean another person's package.
- The registry does not verify who is behind a namespace.

## 4. Accounts and tokens

A registry has no passwords. People sign in with a provider: GitHub or any OpenID Connect provider. An account is tied to the provider and its permanent ID for the person, not to a user name or an email address, which can change hands. The login is chosen at the first sign-in.

Someone hosting a registry chooses the providers. With none, accounts are made with a command on the server.

API tokens are made on the account page.

- A token is random and starts with `charasprite_`, so that secret scanners can recognize a leaked one.
- It is shown once. The registry stores only its SHA-256.
- It has a name, and can have an expiry date.
- It allows only the scopes chosen for it, and can be limited to some namespaces or packages.
- A token never allows more than the role of its account does at that time.

| Scope | Allows |
|---|---|
| `publish_new` | Publishing the first version of a package |
| `publish_update` | Publishing another version of a package |
| `yank` | Yanking and unyanking |
| `manage_namespaces` | Creating namespaces, and adding and removing members |

## 5. Publishing

Only the archive is sent. The registry reads the ID, version, dependencies and everything else from the `chara-package.yaml` in it, so that they cannot disagree.

The registry refuses the archive unless all of these hold:

1. The token has the scope, and its account is a member of the namespace.
2. The archive follows chapter 2, and the names follow chapter 3.
3. `license` of the package, and of each component and extra art that has one, is an SPDX expression of licenses that the registry accepts. They must allow anyone to redistribute the package.
4. For every entry in `dependencies`, the registry has a version that satisfies it, is not yanked, and is not removed.
5. The package passes the validation of `format.md` (chapter 10 there), including shadows, together with the versions of its dependencies that would be installed.
6. The version is higher than every published version of the same series, including yanked ones. Older series can still get new versions.
7. The changes from the newest version of the series that is not yanked or removed are compatible (`compat`).

Every problem found is returned, not only the first. `charasprite-package publish --dry-run` makes the same checks locally, without a token, and shows the files that go into the archive, those left out, its size and both hashes. The registry repeats them, because it cannot trust the client.

The archive is stored before the version is recorded, so a version never points to a missing archive. The version is recorded only if the series has not changed since step 7. Otherwise the checks are made again, so that two uploads at the same time cannot both pass.

### Commands

Authors of packages use the program `charasprite-package`. It is separate from `charasprite-cli`, which is for projects, so that a program that is given a token in CI does nothing else, and changes to drawing and installing do not affect it. No command is in both, except that each has a `check` for its own files.

| Command | |
|---|---|
| `check <folder>` | Validates a package with the dependencies next to it in `packages/`, and shows what is left out of the archive. Does not use the network, so it does not check what depends on the registry |
| `compat <old> <new>` | Checks that a version bump fits the changes between two folders |
| `publish <folder> [--dry-run]` | Checks and publishes |
| `yank`, `unyank <package>@<version>` | |
| `login`, `logout` | Saves or forgets a token. `login` checks it first |

- The registry is given by `--registry`, then the environment variable `CHARASPRITE_REGISTRY`, then the default registry.
- The token is the environment variable `CHARASPRITE_TOKEN`, which is for CI, or else the one saved by `login`. It cannot be given as an argument, because arguments can be seen by other programs and in logs.
- Saved tokens are kept by the URL of the registry in the user's configuration folder, never in a project. A saved token is sent only to its own registry.
- Built programs are attached to GitHub Releases with their SHA-256, so that CI does not have to build them.

### Yanking

A version with a mistake can be **yanked**. It is no longer chosen for new installs, but stays in the index and can be downloaded, so lockfiles that name it keep working. A yank can be undone if newer versions of the series are compatible with that version.

The answer to a yank lists the packages that no longer have a version satisfying their `dependencies`. The yank is done anyway.

### Removal

Only an administrator can **remove** a version, for reasons such as infringement of rights or malicious content. Its archive is deleted. The version stays in the index as `removed` with a short reason, and its number cannot be used again. Installing a lockfile that names it fails with that reason.

## 6. Installing

`charasprite-cli install` puts what `charasprite.yaml` needs in `packages/`, where the library already reads it, and writes `charasprite-lock.yaml`. Loading a project never uses the network or the lockfile.

### Choosing versions

The packages needed are those in `dependencies` of the project, and in turn those in `dependencies` of each chosen version. Different series of a package are chosen separately (`format.md`, chapter 2).

1. Start from the versions in the lockfile.
2. Go through the packages needed. If one has no version yet, or its version is lower than something requires, choose the newest one of that series that is not yanked or removed and whose `format` the tool can read.
3. If the version chosen is still not enough, fail and say which package requires what.
4. Repeat from step 2 until nothing changes, and drop the packages that are no longer needed.

`dependencies` gives only a lowest version, and later versions of a series are compatible, so the newest one always serves everyone. No search over combinations is needed.

A locked version is kept while it is enough, even if a newer one is published or it is yanked. `update` chooses again as if it were not in the lockfile.

### Lockfile

```yaml
# charasprite-lock.yaml
# Generated by charasprite-cli. Do not edit by hand.
version: 1  # version of the lockfile format
registry: "https://registry.example.com"
packages:
  - id: "@alice/winter-clothes"
    version: "1.4.1"
    content_hash: 6ee4d01132d13faddfa7c3348109faa9069c4e772ba5fd8b2f164b5627023517
  - id: "@charasprite/base"
    version: "1.3.0"
    content_hash: 0f3c9a2be1d84c7795a6e2f01b8d3c64e7a95b20d1f86c43927be05a8d14f7c6
```

It is sorted by ID and version, and is committed with the project. Committing `packages/` as well is optional: without it, `install` restores the same files.

### Files in `packages/`

- A download is checked against `checksum` before it is unpacked, and its files against `content_hash`.
- A package is unpacked next to its final place and then moved there, so that a failure does not leave half of one.
- Packages in `packages/` that are not in the lockfile are **local**: ones being made or placed by hand. They are used for the dependencies they satisfy, and are never changed or removed. A lockfile does not list them, and `install` warns about them.
- If the files of a locked package were edited, `install` stops and names them. `--force` replaces them.
- Archives are also kept in the user's cache folder by `content_hash`, and shared by all projects.

### Commands

| Command | |
|---|---|
| `install [--locked] [--offline]` | Installs what the project needs. `--locked` fails instead of changing the lockfile, for CI. `--offline` uses only the cache |
| `add <package>[@<version>]` | Adds to `dependencies`, with the newest version if none is given, and installs |
| `remove <package>` | The reverse of `add` |
| `update [<package>...]` | Moves to the newest versions of the same series |

These are commands of `charasprite-cli`. They need no token.

- The registry is given by `--registry`, then the environment variable `CHARASPRITE_REGISTRY`, then the lockfile, then the default registry.
- An existing lockfile is not moved to another registry without `--registry`.

## 7. API

Bodies are JSON, except archives, which are sent and received as they are. Changes need `Authorization: Bearer <token>`.

| Method | Path | |
|---|---|---|
| `GET` | `/index/@{namespace}/{package}.json` | Index of the package |
| `GET` | `/archives/{checksum}.charapkg` | Archive |
| `GET` | `/api/v1/packages?q=&kind=&rig=&page=` | Search |
| `GET` | `/api/v1/packages/@{namespace}/{package}` | Details: description, members, sizes, dates, publishers |
| `PUT` | `/api/v1/packages` | Publish an archive |
| `PUT` | `/api/v1/packages/@{namespace}/{package}/{version}/yank` | |
| `PUT` | `/api/v1/packages/@{namespace}/{package}/{version}/unyank` | |
| `PUT` | `/api/v1/namespaces/@{namespace}` | Create a namespace |
| `GET` | `/api/v1/namespaces/@{namespace}` | Its members and packages |
| `PUT`, `DELETE` | `/api/v1/namespaces/@{namespace}/members/{login}` | Add, change or remove a member |
| `GET` | `/api/v1/me` | Account of the token |

The index and the archives are outside `/api/v1` so that they can be served as static files, from a CDN or a mirror. Archives never change, so they can be cached forever. The index is cached briefly and checked again with its `ETag`.

### Index

```json
{
  "id": "@alice/winter-clothes",
  "versions": [
    {
      "version": "1.2.0",
      "format": 1,
      "dependencies": {"@charasprite/base": "1.0.0"},
      "checksum": "…",
      "content_hash": "…",
      "yanked": true
    },
    {"version": "1.3.0", "format": 1, "removed": "Infringes the rights of others"}
  ]
}
```

Versions are listed from the lowest. Fields that a client does not know are ignored, unlike in the YAML files, so that fields can be added.

### Errors

A failure answers with `{"code": "…", "message": "…", "problems": ["…"]}`. Clients act on `code`, because `message` is for people and can change. `problems` is present when there can be several. A client treats an unknown code as `other`.

| Code | |
|---|---|
| `bad_request` | The request is malformed |
| `unauthorized` | There is no valid token |
| `forbidden` | The token or the role does not allow it |
| `not_found` | The namespace, package or version does not exist |
| `invalid_package` | The archive or the package has problems |
| `incompatible` | The changes need a new series |
| `too_large` | Over a limit |
| `version_exists` | The version is not higher than those published |
| `name_taken` | The name exists, is reserved, or is too close to another |
| `removed` | An administrator removed the version |
| `rate_limited` | Too many requests |
| `internal` | The registry failed. Trying again may help |

## 8. Pages

- Signing in, accounts, tokens and namespaces
- Searching, and browsing packages by kind of data and by rig
- A page for each package, with its versions, credits, licenses, dependencies and README

A package page also shows its components drawn by the registry with the renderer. Clothes and hair cannot be drawn alone, so they are shown on a default body and head for the rig. How to choose these is not decided. Images are made after publishing, and a failure there does not affect the version.

READMEs come from anyone, so scripts and raw HTML in them are not shown.

## 9. Implementation

| Crate | Role | Depends on |
|---|---|---|
| `package` | Making and reading archives, hashes | `format`. No server, network or GUI |
| `registry-api` | Types and paths of the API | `package` |
| `registry-client` | Calling the API | `registry-api` |
| `package-cli` | The program `charasprite-package`. Not part of `package`, because `registry-client` depends on that, and the server would get what only the program needs | `package`, `registry-client`, `charasprite` |
| `install` | Choosing versions, lockfile, cache, `packages/`. Choosing is separate from input and output, so it can be tested alone | `registry-client` |
| `registry` | Server | `registry-api`, `charasprite` |

`cli` and `gui` use `install`. Loading and rendering depend on none of these.

To check an upload, the server unpacks it into a temporary folder laid out like `packages/`, with its dependencies, and loads that with `charasprite`. This is the same code as in a project.

### Server

- Accounts, sign-in, tokens and archive storage come from `registry_core` of Rune, which was made to be shared by several registries. It is not on crates.io, so it is used from Git at a fixed commit.
- Versions, namespaces and members are in a database, and archives in a separate store by `checksum`. Both have in-memory versions for tests. Back up both.
- By default the database is embedded and archives are in a folder, so hosting a registry needs only one program.
- The database is migrated at startup. A released migration is never edited, and a database newer than the program is refused.
- Requests are limited for each account and address. Every change is recorded with its account, token and time.

`registry_core` needs these changes first, in the Rune repository:

- The prefix of tokens, the name of the session cookie and the user agent are fixed to Rune's. They must be settings.
- A token can be limited to packages, but not to namespaces. Its scopes are fixed too, and have `change_owners` instead of `manage_namespaces`.
- Archives can be stored only in a folder or in memory. A public registry needs object storage.

### Changes needed in `format.md` and the format crate

An unknown field is an error, so new fields must be added before the first release of the format.

- An optional `description` and `repository` in `chara-package.yaml`, for searching and for package pages
- `license` must be an SPDX expression. The library accepts any text now, and only publishing needs to be strict

### Order

1. `package`: archives and hashes. `package-cli` with `check` and `compat`
2. `registry-api`, and `install` against an index and archives in a local folder
3. `registry` with accounts made on the server: namespaces, publishing, yanking
4. `registry-client`, and `login`, `publish` and `yank` in `package-cli`, with built programs for CI
5. Signing in and account pages, then search and package pages
6. Object storage, limits and removal, then opening a public registry
7. Images on package pages, and installing from the GUI

`@charasprite/base` stays at 0.x until chapter 12 of `format.md` is settled, because other packages build on it.

### Not decided

- Address and hosting of the public registry
- Which licenses it accepts, in particular those that forbid commercial use (NC) or changes (ND). A look recolors components and combines them, which ND may not allow
- Publishing from CI without a stored token (trusted publishing)

## 10. Relation to Rune

Based on `rmod`, `rmod_api`, `rmod_registry`, `registry_core`, `scribe` and `rune_manifest` at commit `8403819`.

### Taken as it is

- Reproducible archives that hold only known files, and a limit on the size after decompression
- Separate hashes of the archive and of its content
- Publishing only the archive, with everything read from the manifest in it
- Versions that are never replaced, and yanked ones that can still be downloaded
- Refusing names that differ only in `-` and `_`
- An index that can be served as static files, and errors with codes
- Signing in with providers, and tokens with scopes, stored as hashes
- Storing the archive before the record, and archives apart from the database
- A lockfile with content hashes, which is kept even after a newer version or a yank
- One small crate for each part, and stores that can be replaced in tests

### Changed

| Rune | charasprite | Reason |
|---|---|---|
| Mod names are flat, and each mod has owners | Namespaces have members | IDs already contain the namespace |
| Version requirements of SemVer | Lowest version in a series | Already defined by `format.md`. Choosing needs no solver |
| A dependency only has to exist | It must have a version that satisfies the requirement, and the package is validated with it | The data can be checked completely, unlike code |
| Compatibility between versions is left to authors | Checked when publishing | `compat` already does it |
| An archive has two files | It has many text files | A package is made of them. Rules for paths and line endings are added |
| Mods are in a store shared by projects | Packages are in the project, and only the cache is shared | The library reads `packages/`, and games can ship it |
| `install` prefers a stored version over a newer one in the registry | It always chooses the newest | The result does not depend on what the computer has |
| The lockfile has only mods declared by the project | It has every package needed | Packages depend on each other |
| `compat.rune` limits the versions of Rune | `format` is in the index | It is what decides whether a tool can read a package |

### Not taken

- Signing the index, which Rune does for its runtimes. Those are programs, and packages contain only data. Hashes show that a download matches the index, but do not protect against a registry that was taken over
- `path` dependencies. Local packages are placed in `packages/`
