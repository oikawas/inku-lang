# Sign in with ChatGPT

Draw using the allowance granted when you sign in to ChatGPT. Its credentials and allowance are separate from the OpenAI API Platform key connection. Eligibility and models are established by actual authorization and the account's catalog. [Official overview](https://developers.openai.com/siwc/token-sharing-open-source)

## Requirements

Explicitly set `INKU_CHATGPT_PLAN_ENABLED=1` and use developer mode, single-user mode, or explicit `INKU_CHATGPT_SELF_HOSTED=1` with verified self-hosted startup. The last option supports released containers with ordinary account sign-in and no developer mode. Administrators also need their own connection and `chatgpt.tokens.use.direct` permission. In single-user mode, only the fixed account owns it. A visible screen does not mean OAuth is complete.

Initial local support covered source installations with the Web, API and browser on one PC. Server/Web also supports Sign in with ChatGPT for colophons and demo instruction generation. A Docker Desktop container publishes a fixed callback port on the PC's loopback, and the Server inside receives the return itself (see "Connect released or source-built containers" below). Model inspection remains outside scope. See the [Android specification](../../android/ANDROID_SPEC.md) for Android and the [Swift specification](../../apple/SWIFT_SPEC.md) for Apple (macOS, iPad, and iPhone).

## Publish a Vision model

In Settings → Models, open Select models for Sign in with ChatGPT and save each model's LLM/Vision purposes and publication state. Models without saved purposes default to both; a model with no purpose cannot be published. The Vision filter shows the applicable models. Published Vision models appear as Sign in with ChatGPT in Vision pickers such as colophons, drawing from an image, and review. Model details are reference information from the catalog.

Purposes are stored in the registration's `model_purposes`. Responses from `GET/PUT /api/me/chatgpt/models/settings` include each model's `purposes` and existing `enabled`/`enabled_models` fields. PUT accepts `profile_id`, `generation`, `published_models` and an optional `model_purposes` map. Omitting the map preserves existing purposes; supplying it updates only the named models.

Vision requests pin the owner, profile ID and generation at the start and send images and text to Responses. They send no tools, temperature or output-token limit and concatenate `output_text` from the completed response. Unpublished, unlisted or non-Vision models are refused before sending with `chatgpt_model_not_offered`. Disconnected, incomplete or refused output is not used as an answer. Colophon caches also separate registrations and are not reused for a model whose publication was withdrawn.

## Connect on the same PC

First synchronize locked dependencies from the Server source directory with `uv sync --frozen --inexact`. The shared core's native wheel is required: build and install it as described in [Server Setup](../../SETUP.md#server-setup), and rebuild it whenever `core/` changes. The startup and authorization helpers below use `--no-sync` to preserve the installed wheel. Run with your existing DB and administrator settings:

```sh
INKU_CHATGPT_PLAN_ENABLED=1 INKU_DEVELOPER_MODE=1 \
  uv run --frozen --no-sync inku-chatgpt serve --host 127.0.0.1 --port 8100
```

Choose “Sign in to ChatGPT” in Sign in with ChatGPT settings, sign in and grant permission. The callback is `http://127.0.0.1:<port>/auth/callback` on that PC. The return page follows the settings language and distinguishes completed authorization from failure. Declining, cancelling or exceeding five minutes fails. If a popup is blocked, open “Open the sign-in page again” on screen. Startup uses one worker without reload; direct uvicorn startup and local LAN binding do not enable it. After authorization, configure published models as described under Registrations, models and usage below, then select a drawing model. [Sign-in procedure](https://developers.openai.com/siwc/token-sharing-open-source/sign-in)

## Connect a self-hosted installation on another host

Choose Connect with inku ChatGPT on the independent Sign in with ChatGPT tab to open the inku ChatGPT helper installed on this Mac. Chrome or Brave asks at the top of its window whether to open the application; choose Open inku ChatGPT. If it does not open, use Open inku ChatGPT again shown on screen. The operator must set up the dedicated helper on this Mac first.

The Mac confirmation shows the inku account name and ID and the destination host ID, obtained through the protected connection. Confirm the destination to open OpenAI sign-in and consent in the Chrome or Brave browser where setup began, then return to the callback in that browser. Failure to open the browser does not switch to another one. The helper seals and transfers the registration once after authorization. When you return to the Web page, it reads the connection state again. Mac confirmation, completion and failure messages follow the settings language; OpenAI supplies its own sign-in page text. A failure shows a reason and stops without an automatic retry. A Mac already bound to another inku account rejects the connection.

The `inku-chatgpt://connect` launch link carries the account ID, consent action, a new-registration flag (`new_registration=1`, only after the account changed), a fixed browser choice (`chrome` or `brave`) and display language (`ja` or `en`). It accepts no arbitrary application or command. Brave is identified through its public `navigator.brave.isBrave()` API. [Official Brave guidance](https://github.com/brave/brave-browser/wiki/Detecting-Brave-(for-Websites)). The link contains no OAuth URL, code, token or registration payload. Existing display, model, and server settings stay on their original pages. The following describes the same connection for operators.

Authorize on the Mac, then let the self-hosted installation own renewal exclusively. Migrating the entire Web to HTTPS is not required. Codes and tokens do not pass through LAN HTTP. OpenAI uses fixed HTTPS endpoints, the Mac callback uses HTTP loopback, and the selected registration moves through the operator's protected, dedicated SSH transport. [Official procedure](https://developers.openai.com/siwc/token-sharing-open-source/self-hosted-vms)

Retain explicit enablement and the mode requirement, and start the self-hosted installation with:

```sh
uv run --frozen --no-sync inku-chatgpt serve --self-hosted --host 0.0.0.0 --port 8100
```

The operator fixes `inku-chatgpt recipient --owner-id <verified-owner-id>` to the DB-verified account and safely returns its public recipient JSON to the Mac. Store it as a 0600 file, then authorize using this application's dedicated helper:

In the Mac's Server source directory, run `uv sync --frozen --inexact`, then build and install the shared core's native wheel as described in [Server Setup](../../SETUP.md#server-setup). Rebuild the wheel whenever `core/` changes.

```sh
INKU_CHATGPT_PLAN_ENABLED=1 INKU_DEVELOPER_MODE=1 \
  uv run --frozen --no-sync inku-chatgpt authorize --recipient recipient.json \
  --browser brave --language ja
```

The CLI accepts only `chrome` or `brave` for `--browser` and `ja` or `en` for `--language`. Legacy CLI calls that omit these retain Chrome and English. Confirm the ChatGPT account and consent in the selected browser. Seal one registration with the successful result's nonsecret `profile_id`:

```sh
INKU_CHATGPT_PLAN_ENABLED=1 INKU_DEVELOPER_MODE=1 \
  uv run --frozen --no-sync inku-chatgpt export --recipient recipient.json \
  --profile-id <profile-id> --output sealed.json
```

The dedicated SSH transport sends only the sealed JSON to the receiving `inku-chatgpt import` through standard input. It does not enter general source deployment or LAN API upload. A recipient lasts 30 minutes. An identical envelope replay returns the same receipt; a changed replay is rejected.

Export removes the Mac's tokens and relinquishes renewal ownership before completing. Import retains the receiving installation's host ID and encrypts with its own host key. Keys are not shared, and a failed export does not revive an old refresh token. Each host has one registration. Authorize signs it in again with its saved client ID and the kept ID token as `id_token_hint`, so OpenAI lists no new entry; only a host without one registers anew. Explicitly add `--consent` to grant usage permission, and `--new-registration` to change to another ChatGPT account (it replaces the registration). A failed initial exchange retains the issued client ID; the next authorize retries with it.

## Connect released or source-built containers

Docker Desktop's `deploy/docker-desktop/compose.yaml` and the source-build `compose.yaml` run the containers on the browser's own PC. With `INKU_CHATGPT_PLAN_ENABLED=1` and `INKU_CHATGPT_SELF_HOSTED=1` added to `.env` before starting, connecting is one button: Sign in to ChatGPT, under Sign in with ChatGPT in the Web's settings. No helper app, command or registration transfer is needed. Once OpenAI's sign-in and consent are done in that browser, the Server in the container receives the return and completes the authorization and storage itself. The screen shows Connected; then publish and choose models under "Registrations, models and usage" below.

The return port is `INKU_CHATGPT_CALLBACK_PORT` (default 18455). Compose publishes it on the PC's `127.0.0.1` only, with the same number inside the container, where the Server listens on `INKU_CHATGPT_CALLBACK_BIND=0.0.0.0`. The callback is `http://127.0.0.1:18455/auth/callback`, unreachable from other PCs on the LAN. If another program holds the port when the containers start, Docker does not start them; set another `INKU_CHATGPT_CALLBACK_PORT` in `.env`. One sign-in listens on the port at a time; a new start while an earlier one holds it is refused with `chatgpt_attempt_busy`. A self-hosted installation without the port (such as the LAN server's `deploy/compose.yaml`) uses the other route below.

Set `INKU_CHATGPT_PLAN_ENABLED=1` and `INKU_CHATGPT_SELF_HOSTED=1` in the selected Compose installation's `.env`. Released `deploy/compose.yaml` retains ordinary account sign-in and `INKU_DEVELOPER_MODE=0`. Source-build `compose.yaml` accepts the same ChatGPT settings. When both flags are enabled, the API image's `inku-server` uses the same verified entrypoint as `inku-chatgpt serve --self-hosted`, with one worker and no reload. Environment flags alone never enable direct uvicorn startup.

Container storage is `/data/chatgpt` on the API's persistent volume. UID 10001 owns its 0700 directory and 0600 files; recreating the container retains its host ID and dedicated encryption key. Authorize anew for this container instead of copying another source installation's credential directory or key. Deleting the volume loses this identity and its credentials. A manually prepared directory on an existing volume must have the same owner and permissions.

### Another route: transfer through the Mac helper and the CLI

On a LAN server, where the browser is on another PC, the return cannot reach the container. Sign in on a Mac and transfer the registration. For the dedicated Mac helper, the launch link adds `target=container` only when the server returns the fixed `helper_target=container`. The operator must configure the helper's fixed container destination first. Links cannot select a host, path or command. The source installation's default link omits the target.

For a generic operator workflow, verify the owner ID and create a public recipient in the Compose directory on the container host:

The container image includes the native wheel, so `recipient` and `import` run from the container host need no wheel preparation there.

```sh
umask 077
docker compose exec -T --user 10001:10001 api \
  inku-chatgpt recipient --owner-id <verified-owner-id> > recipient.json
```

Send the recipient to the Mac through protected SSH or an equivalent secure connection and save it as a 0600 file. On the Mac, use a dedicated credential directory for this container; the author signs in and consents in Chrome. The callback is on the Mac's `127.0.0.1`, outside Docker.

In the Mac's Server source directory, run `uv sync --frozen --inexact`, then build and install the shared core's native wheel as described in [Server Setup](../../SETUP.md#server-setup). Rebuild the wheel whenever `core/` changes.

```sh
INKU_CHATGPT_PLAN_ENABLED=1 INKU_DEVELOPER_MODE=1 \
  INKU_CHATGPT_AUTH_DIR="$HOME/.config/inku-chatgpt-container" \
  uv run --frozen --no-sync inku-chatgpt authorize --recipient recipient.json \
  --browser chrome --language en --consent
INKU_CHATGPT_PLAN_ENABLED=1 INKU_DEVELOPER_MODE=1 \
  INKU_CHATGPT_AUTH_DIR="$HOME/.config/inku-chatgpt-container" \
  uv run --frozen --no-sync inku-chatgpt export --recipient recipient.json \
  --profile-id <profile-id> --output sealed.json
```

Send only the sealed JSON to the container host through the protected connection, then import from its 0600 file into the API's standard input:

```sh
docker compose exec -T --user 10001:10001 api inku-chatgpt import < sealed.json
```

Recipient/import verify the DB owner and configured mode; a CLI invocation does not claim a running API process. After import, only the container owns refresh. Open the Web's "Sign in with ChatGPT" screen again so it reads the connection, select and save published models, then explicitly select a drawing model.

## Registrations, models and usage

After connecting, follow the guide to Open model settings. Select Sign in with ChatGPT in Settings → Models, then Select models → Fetch model list. Check the retrieved count and names, select models to publish and Save. This is the same dialog as other providers, but publication applies only to the connected owner. No API key or endpoint URL is configured. Empty catalogs and failures show a reason. Existing connections also need to save this publication choice once.

Then open the drawing model picker and choose one Sign in with ChatGPT drawing model. Fetching alone neither publishes nor selects models. Ordinary users manage only their own ChatGPT models; administrators also retain shared provider administration.

On the Description tab, the Manage usage link to the right of the model name opens ChatGPT usage settings in a new tab. An unavailable selected model displays a warning.

After a drawing fails, select another model and draw again. Starting the new drawing clears the previous failure display without reloading the page.

Settings show the one connection's registration label and state, with the one action of that state (sign in, grant the plan, resume after the usage limit, or sign in with a new registration after the account changed). Tokens, PKCE verifiers, ID tokens and authorization URLs never enter screens, logs or browser storage. Each host has one registration: the first read after a start tidies away other and unfinished registrations. Limits are one pending authorization per owner and four overall. Storage defaults to `~/.config/ddl-server/chatgpt`, overridden by `INKU_CHATGPT_AUTH_DIR`, with a 0700 directory and 0600 files. A dedicated `credential.key` encrypts `enc:v1:` records. Plaintext compatibility and silently ignored decryption failures are unsupported. Existing API-key encryption is unchanged.

Models with `models[].visibility=list` retain OpenAI's order and `display_name`; published models can be selected as `chatgpt:<slug>`. inku publication is separate from OpenAI visibility and is encrypted per owner/profile. Reauthorization and recipient-host reimport of the same verified identity retain these choices. Models do not enter shared API-key providers or bare-name ownership. External catalogs have a five-minute cache per owner/profile/generation; opening settings or the drawing picker reads the saved list without fetching externally. Disconnecting, a new generation after reauthorization or changing modes discards candidates. Missing or unpublished selections stay unavailable; another provider requires an explicit choice.

Supplementary messages may accompany the required completed function call; only its arguments are used. Message text is never interpreted as pipeline JSON. A drawing function-call format mismatch requests response diagnostics, rather than reauthorization.

Quota blocks subsequent requests for that registration. Requests already sent continue until their answer arrives. “Manage usage” opens ChatGPT usage settings; choose “Check usage and retry” after recovery. A 401/403 alone does not delete tokens. Authorization, quota, unsupported capabilities and temporary transport errors remain distinct. [Models and inference](https://developers.openai.com/siwc/token-sharing-open-source/models-and-inference), [recovery](https://developers.openai.com/siwc/token-sharing-open-source/errors-and-recovery).

## Painting and sign-out

Sketch text, catalog selection, In words (`read_and_draw`: Writing and Review), Fill the plan, composition reading, the laws stage, the color stage, drawing from an image (when a published Vision model is selected), visible-hole completion, and work title (`work_title`) use the same drawing model. The composition reading accepts `read_composition`, the laws stage `choose_laws` and the color stage `choose_colors`; each records observation time and usage under `composition`, `laws` and `colors`, separately from the primary writing stage. Shared Rust decides the default fallback when a reading, the laws or the colors are unavailable. Rust prompts, schemas, validation, retry authority and Score/SVG remain in place. Responses uses `store:false` and SSE, omits the old temperature and output-token parameters, and receives the required JSON through one namespaced function call. Only a valid `response.completed` is accepted. A cut stream, refusal, unknown tool, size overflow or later quota error fails even if partial JSON exists.

Executions pin their starting profile and generation; a reauthorization affects later executions. Cancel, sign-out, inku logout, mode changes and Server shutdown stop new traffic and late-result adoption. Each profile has up to four requests in flight at once, and more wait for a place; owner-level locking serializes refresh. Sign-out, a separate button confirmed in place, removes local tokens immediately while retaining registration identity, client ID, host ID and publication settings. OpenAI has no API to delete a registration, so inku has no delete. ChatGPT's settings can remove inku's connection; signing in after that is a new registration. Failed remote revocation is shown as unconfirmed. [Sessions](https://developers.openai.com/siwc/token-sharing-open-source/profiles-and-sessions).

## Interpreting verification results

Implementation, HTTP mocks, deployment, account OAuth/import and real-account inference are separate outcomes. A visible screen or successful mock does not establish eligibility or real-model painting. After account OAuth/import, verify a short drawing with one offered model. [Limitations](https://developers.openai.com/siwc/token-sharing-open-source/preview-limitations).
