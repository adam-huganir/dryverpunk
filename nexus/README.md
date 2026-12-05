# Nexus Mods Metadata

Source-controlled metadata, page copy, and media staging for the **Dryverpunk** page on Nexus Mods.

Nexus Mods' Upload API (`Nexus-Mods/upload-action` in `.github/workflows/release.yaml`) handles **file uploads, versions, and changelogs**, while the mod page description, summary, requirements, permissions, tags, and images are managed in the Nexus Mods web UI. Keeping them here tracks changes alongside the code.

## Contents

| File | Maps to in Nexus Mods UI |
| --- | --- |
| `metadata.yaml` | Mod Details (name, category, summary, tags, content flags), Requirements, Permissions toggles, and the `mod_id`/`file_id` used by `.github/workflows/release.yaml`. |
| `description.bbcode` | **Edit Description** (paste in BBCode mode). |
| `credits.bbcode` | **Permissions and credits** -> Author's instructions / Credits text. |
| `file-descriptions.yaml` | The uploaded file version's description on the **Files** tab (max 255 characters), one entry per release. The release workflow uploads the tag's entry and fails before building without one. |
| `media/` | Main image, optional header banner, and gallery screenshots. |

## Media Guidelines

- **Main image (required):** 16:9 (e.g. `1920x1080`), PNG or JPG, clear title/visual with no clipped edges when cropped to thumbnail.
- **Header banner (optional):** `2560x640` (or `1920x480`), dark/low-contrast lower area for page title legibility.
- **Gallery screenshots:** In-game shots of the Mod Settings -> Dryverpunk page, optional HUD widgets (wheel, tachometer, pedals, force feedback cue), and the CET Dryverpunk status window.
- **Images in the description (GIFs too):** upload them on the mod page's **Images** tab, then use the image's direct `staticdelivery.nexusmods.com` URL in an `[img]` tag in `description.bbcode`. Nexus serves animated GIFs from there. Don't commit large GIFs or videos: they would stay in the git history for good.

## Initial Publish Checklist

1. Build or download a tagged release zip (`dryverpunk-v<version>.zip` from GitHub Releases).
2. Create the mod page on [Nexus Mods (Cyberpunk 2077)](https://www.nexusmods.com/cyberpunk2077) using `metadata.yaml`, `description.bbcode`, `credits.bbcode`, and images from `media/`.
3. Upload the initial zip manually as the **Main** file.
4. Record the IDs, in `nexus/metadata.yaml` and the workflow: the mod page is **40225**, the main file's **`file_id`** is **8502294** (Manage Files -> Advanced). The workflow's **`mod_id`** is the v3 API's mod ID, **14315126037793**: the composite `(gameId << 32) | modId` with Cyberpunk 2077's game ID 3333, which `GET https://api.nexusmods.com/v3/games/cyberpunk2077/mods/40225` returns as `id`. The page's 40225 there makes the changelog step fail with "Mod not found". API reference: [api-docs.nexusmods.com](https://api-docs.nexusmods.com), spec at `https://api.nexusmods.com/openapi.yaml`; listing a mod's changelogs (`GET https://api.nexusmods.com/v3/mods/14315126037793/changelogs`) needs no key, so it checks the ID.
5. Generate a Nexus Mods API key in your Nexus account settings and add it as the GitHub repository secret `NEXUSMODS_API_KEY`.
6. Nothing to edit: the `Upload to Nexus Mods` step runs on every tag.
