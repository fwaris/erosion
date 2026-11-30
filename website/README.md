# Erosion website

The landing page and searchable developer guides build into `public/`. The site uses MkDocs Material’s local index; published searches run in the visitor’s browser. The device guide includes the existing repository guide during the build.

## Preview locally

Create a Python 3.12 environment outside the repository. On Windows, run the following from the repository root:

```powershell
$venv = Join-Path $env:LOCALAPPDATA 'venvs/erosion-docs'
py -3.12 -m venv $venv
& "$venv/Scripts/python.exe" -m pip install -r website/requirements.txt
& "$venv/Scripts/python.exe" -m mkdocs serve
```

On macOS or Linux:

```sh
python3.12 -m venv "$HOME/.venvs/erosion-docs"
. "$HOME/.venvs/erosion-docs/bin/activate"
python -m pip install -r website/requirements.txt
python -m mkdocs serve
```

Open the local URL printed by MkDocs. Edit articles under `website/docs/`, the landing page under `website/theme/`, and navigation in `mkdocs.yml`. Replace `serve` with `build --strict` in the command above to build a deployable copy and check documentation links. Serve the generated directory over HTTP to use search.

## Publish the public documentation

The site at <https://fwaris.github.io/erosion-site/> is served from the root of the `main` branch in the separate `fwaris/erosion-site` repository. Edit the Markdown and landing page in this framework repository first. Set `CI_PAGES_URL` to the public site address and run `python -m mkdocs build --strict` from the framework root. Copy the contents of `public/` to the website checkout, keeping its `.git` directory and `.nojekyll` file. Review and commit the generated changes there. After pushing, check an edited page at the public address.

## Publish on GitLab Pages

Put the repository, including `.gitlab-ci.yml`, on a GitLab project with Pages enabled and a CI runner that can run the Python container. A default-branch pipeline builds the site and publishes `public/`. In GitLab, open **Deploy → Pages** for the assigned address and access settings. The generated pages use relative links so the same build can live at a domain root or under a project path. The supplied job targets GitLab 17.10 or newer.

The framework crate is named `erosion-ui`. Rust code imports it as `erosion_ui`.
