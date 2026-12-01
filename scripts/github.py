"""Publish the explicitly requested repository and manually dispatch its workflows."""
import argparse
import json
import os
import subprocess
import urllib.error
import urllib.request

REPOSITORY = "Pudding-Player/pudding-pet"


def api(method, endpoint, body=None):
    token = os.environ.get("GH_TOKEN") or os.environ.get("GITHUB_TOKEN")
    if not token:
        env = {**os.environ, "GIT_TERMINAL_PROMPT": "0", "GCM_INTERACTIVE": "never"}
        result = subprocess.run(
            ["git", "credential", "fill"],
            input="protocol=https\nhost=github.com\n\n",
            text=True, capture_output=True, check=True, env=env,
        )
        fields = dict(line.split("=", 1) for line in result.stdout.splitlines() if "=" in line)
        token = fields["password"]
    request = urllib.request.Request(
        "https://api.github.com" + endpoint,
        method=method,
        data=json.dumps(body).encode() if body is not None else None,
        headers={
            "Authorization": "Bearer " + token,
            "Accept": "application/vnd.github+json",
            "Content-Type": "application/json",
            "User-Agent": "Pudding-Pet-Publisher",
            "X-GitHub-Api-Version": "2022-11-28",
        },
    )
    with urllib.request.urlopen(request, timeout=60) as response:
        raw = response.read()
        return json.loads(raw) if raw else {}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("action", choices=["create", "enable-pages", "dispatch", "status"])
    parser.add_argument("workflow", nargs="?", default="pages.yml")
    args = parser.parse_args()
    base = "/repos/" + REPOSITORY
    if args.action == "create":
        result = api("POST", "/orgs/Pudding-Player/repos", {
            "name": "pudding-pet", "private": False, "auto_init": False,
            "description": "Pudding Live2D 桌宠，支持网页体验、透明桌面摆放和声明式交互插件。",
            "homepage": "https://pudding-player.github.io/pudding-pet/",
            "has_issues": True, "has_wiki": False,
        })
        print(result["html_url"])
    elif args.action == "enable-pages":
        result = api("POST", base + "/pages", {"build_type": "workflow"})
        print(result.get("html_url", "Pages configured"))
    elif args.action == "dispatch":
        api("POST", base + "/actions/workflows/" + args.workflow + "/dispatches", {"ref": "main"})
        print("Manually dispatched " + args.workflow)
    else:
        result = api("GET", base + "/actions/workflows/" + args.workflow + "/runs?per_page=3")
        for run in result["workflow_runs"]:
            print(json.dumps({k: run.get(k) for k in ["id", "status", "conclusion", "html_url", "head_sha"]}))


if __name__ == "__main__":
    main()
