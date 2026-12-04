# Mail Viewer

Mail Viewer previews the Yii 1 mail templates of the SHARC portal without the
portal. It renders a template with real PHP, but replaces `Yii`, `CHtml`,
`ThemeStyle`, the models, and every other application class with stubs that read
a JSON fixture. No application code or configuration is loaded, so the secrets
in the portal repository stay where they are.

The app is built with Tauri 2 and Vue 3, like boxoffice-viewer. Rust lists the
templates, keeps the fixtures, and runs PHP. Vue only shows what Rust returns.

## Features

- **Preview**: the rendered mail in an 800 px, 375 px, or full-width frame, next
  to the fixture editor. Edits in the editor render as you type.
- **Problems**: PHP errors, warnings, and every value the fixture or settings
  don't provide, with file and line. For a missing variable, fixture field,
  method value, model list, theme value, or constant, click **Add** to add it.
  The default value is the missing name itself, so the preview shows where it's
  used.
- **Folder tree**: the sidebar lists every `.php` file below the templates
  folder, in its folders. You can choose the top folder of a checkout. Folders
  that only hold one folder show as one row, such as `protected/views`.
- **Live reload**: when a template, a partial, the fixture, the layout, or the
  settings change on disk, the preview renders again.
- **HTML**: the rendered HTML, to copy into a mail tester.
- **JPG export**: in the preview, click **JPG** to save the mail as an image, as
  a headless browser renders it at the frame width (800 px, or 375 px on
  mobile), at twice the resolution. Mails taller than 7,500 px are cut off.
- **Drafts**: edits that Claude Code made through the MCP server, each with a
  diff and **Apply** or **Discard**. For details, see
  [Edit with Claude Code](#edit-with-claude-code).
- **Settings**: the theme colours, constants, params, and layout that the stubs
  return.

## Project layout

| Path | Contents |
| --- | --- |
| `crates/mail-core` | The workspace, the fixtures, the PHP runner, and the command dispatcher `Session::handle`. |
| `crates/mail-core/php` | `harness.php` with the stubs, and the built-in stand-in layout. Both are embedded in the binary. |
| `crates/mail-core/src/mcp.rs` | The MCP tools for Claude Code. `editing.rs` decides which files they reach, and `drafts.rs` stores the drafts. |
| `crates/mcp-http` | The MCP endpoint over HTTP on 127.0.0.1, for the dev server and the Tauri app. |
| `crates/dev-server` | A small HTTP server that exposes the same commands, so the UI also runs in a browser. It also serves `/mcp`. |
| `src-tauri` | The Tauri shell. One `call` command forwards to `Session::handle`. |
| `src` | The Vue frontend. `src/api.ts` sends every command through Tauri IPC or the dev server. |
| `workspace` | Your settings and fixtures, used by debug builds and the dev server. Created on first start and ignored by Git. |
| `examples` | The trailer subscription report and a workspace for it. The tests use it; to try the app with it, start the dev server with `--workspace examples/workspace`. |

## Prerequisites

- Rust (stable).
- Node.js 22 or later.
- PHP 8.1 or later on the `PATH`, or set `php` in the settings.
- For the JPG export only: Chrome, Chromium, or Edge on the `PATH`, or set
  `browser` in the settings.
- The Tauri 2 system dependencies for your platform. For more information, see
  [Tauri prerequisites](https://tauri.app/start/prerequisites/).

## Run the desktop app

1. Install the frontend dependencies:

   ```
   npm install
   ```

1. Start the app in development mode:

   ```
   npm run tauri dev
   ```

1. To preview your own templates, in the sidebar, click the folder icon next to
   **Templates**, and then choose the folder with the mail views in your local
   checkout of the portal.

Debug builds use the `workspace` folder of this repository. Release builds keep
their workspace in the app data folder. To use another folder, set
`MAIL_VIEWER_WORKSPACE`.

## Run the UI in a browser

1. Start the dev server:

   ```
   npm run dev-server
   ```

   To use another workspace, add `-- --workspace WORKSPACE_FOLDER`.

1. In a second terminal, start Vite:

   ```
   npm run dev
   ```

1. Open `http://localhost:1430`.

The ports differ from boxoffice-viewer's, so both apps can run at the same time.

## Fixtures

Each template has one fixture, `workspace/fixtures/<template path>.json`. A
template without a fixture gets a skeleton built from its `@var` annotations and
its `Class::model()` calls. Click **Save** to keep it.

```json
{
  "variables": {
    "theatre": "Cine Lumière",
    "trailerDownloads": [
      {
        "dcpfile_type": 1,
        "finished_day": "2026-11-27",
        "trailerVersion": {
          "getFileDescription()": "FTR-1 · 2D · 5.1",
          "trailer": { "name": "Noite Azul", "getTrailerName()": "Trailer 2" }
        }
      }
    ]
  },
  "models": {
    "TrailerDownloadLogEntry": [{ "mcu_download_id": 5102, "ident": "PUSH: Cidade de Vidro" }]
  },
  "language": "pt"
}
```

- `variables` become the view's variables. JSON objects become fixture objects,
  and JSON arrays stay PHP arrays.
- A fixture object answers a property read with the field of that name. It
  answers a method call with the field `"name()"`, the field `"name"`, or, for
  `getX()`, `isX()`, and `hasX()`, the field `x`.
- `models` lists the records per class. `findByAttributes`, `findAllByAttributes`,
  `findByPk`, `findAll`, `find`, `count`, and `exists` search them. Conditions
  and criteria are ignored, and the app reports that as a warning.
- `language` overrides the settings language for this template.

**Add** puts fixture values into the editor, unsaved, like any other edit.
Settings values go straight into `settings.json`, which the app then rewrites
with its own formatting and the same key order.

## Edit with Claude Code

The app serves an MCP endpoint at `http://127.0.0.1:8797/mcp`, in the desktop
app and the dev server alike. Claude Code can then edit the templates without
access to their folders: the app reads and writes on your behalf.

1. In **Settings**, under **Claude Code**, click **Copy**.
1. Run the copied command once in a terminal. It looks like this:

   ```
   claude mcp add --transport http mail-viewer http://127.0.0.1:8797/mcp --header "Authorization: Bearer TOKEN"
   ```

1. Ask Claude Code to change a template or the layout.

Claude Code gets these tools: `list_files`, `read_file`, `write_draft`,
`edit_draft`, `render`, `list_drafts`, and `discard_draft`.

- Edits become drafts in `workspace/drafts`. The real files only change when you
  click **Apply** in the **Drafts** view, which keeps the previous version in
  `workspace/backups`. Claude Code can't apply drafts.
- The preview renders drafts by default. To compare, switch the view bar from
  **Drafts** to **Original**.
- If the real file changed since a draft started, **Apply** becomes **Apply
  anyway**, which overwrites those changes.
- The tools reach only the `.php` files below `templatesDir` and the layout file,
  in every language. Config files and alias folders stay out of reach.
- The endpoint answers only requests to 127.0.0.1 or localhost that carry the
  token from `mcpToken` in the settings and come from no foreign web page. To
  lock out an old configuration, change the token.
- The desktop app uses port 8797, or `MAIL_VIEWER_MCP_PORT`. When the dev
  server already uses that port, the desktop app runs without the endpoint.

## Settings

The **Settings** view edits `workspace/settings.json` and lists every key.
Relative paths in it are relative to the workspace folder.

`{language}` in `templatesDir`, `layout`, and `aliases` stands for the render
language: the one picked in the preview, else the fixture's `language`, else the
settings' `language`. With per-language mail folders, one setting then covers all
languages, and each template keeps one fixture for all of them:

```json
"templatesDir": "/path/to/protected/messages/{language}/mail",
"layout": "/path/to/protected/messages/{language}/mail/layouts/sharcTrailerportal.php",
"messagesDir": "/path/to/protected/messages"
```

The template list comes from the settings' own language. A template that a
language lacks fails with "template … does not exist" in that language.

The `layout` key is `"builtin"` by default: a stand-in for the SHARC mail layout,
rebuilt from a rendered trailer mail. It has no head styles or media queries, so
for an exact preview, set `layout` to a copy of the real layout. The harness
renders that file with the rendered template in `$content`.

`theme` holds the defaults of dcwms' `ThemeStyle` (`protected/components/ThemeStyle.php`),
which the default settings copy. As in dcwms, a non-empty `params.design.<group>.<key>`
overrides them, keys match regardless of case, and a key without a default falls
back to `contentBackgroundColor`.

## What the stubs cover

| Stub | Behavior |
| --- | --- |
| `Yii::t` | Translates from `messagesDir/<language>/<category>.php` if set, otherwise returns the source string. Plural forms aren't evaluated. |
| `Yii::app()` | `params`, `language`, `baseUrl`, `createUrl`, `createAbsoluteUrl`. Anything else returns `null` with a warning. |
| `Yii::getPathOfAlias` | Resolves the root from `aliases` in the settings. Without an entry, `application` is the nearest `protected` folder above the templates folder, and `webroot` is the folder above that. An alias can list several folders, such as an overwrite folder and then the base checkout: a view file missing from the first folder is looked up in the next ones. |
| `Yii::import`, `Yii::log`, `Yii::trace` | Do nothing. Classes don't need importing, because every unknown class gets a stub. Any other `Yii::` method returns `null` with a warning. |
| `CHtml` | `encode`, `decode`, `tag`, `link`, `mailto`, `image`, `normalizeUrl`, `renderAttributes`. |
| `ThemeStyle::get` | `params.design[group][key]`, else `theme[group][key]` regardless of case, else `contentBackgroundColor`, like dcwms' `ThemeStyle`. |
| `$this` | `renderPartial` and `render` (relative to the template, then to the templates folder), `createUrl`, `createAbsoluteUrl`. |
| `renderInternal`, `renderFile` | On any stub object, such as a `new CController(…)`: render the view file at that path with the given data. |
| Any other class | Generated on first use, with the constants from `classConstants`. A static call returns its value from `staticMethods[class][method]`, whatever the arguments; other static calls and all instance calls return `null` with a warning. |

An undefined global constant stops rendering, because PHP treats it as an error.
Add it under `constants`.

## Test

```
cargo test -p mail-core
```

The integration tests render the example template. They need `php` and are
skipped without it.

To check the frontend types, run `npx vue-tsc --noEmit`.

## Security notes

- The preview frame is sandboxed without scripts. It can load remote images.
- `dangerousDisableAssetCspModification` is set for `style-src`. Otherwise Tauri
  adds a nonce to `style-src`, browsers then ignore `'unsafe-inline'`, and the
  inline styles of the mail stop working.
- The templates run as PHP with your user's rights. Only open templates you
  would run anyway.
