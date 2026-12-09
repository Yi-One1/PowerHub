"""`.gitignore` 守卫：本地规则文件不进版本库，且既有忽略项不被顺手删掉。

为什么要守：`AGENTS.md` 是只在本机生效的项目规则（含个人红线、协作约定），
一旦被误提交就会跟着仓库跑到别人机器上；反过来，如果为了加这一条而把
`dist/`、`.venv/` 之类的规则弄丢，下一次提交就会把几十 MB 的产物和虚拟环境塞进去。
两条都很难在 review 时用眼睛发现，所以用测试钉住。

三道断言：
1. `AGENTS.md` 确实出现在 `.gitignore` 的有效规则里（跳过注释与空行）；
2. `git check-ignore` 实际认账（没装 git 或不在仓库里时 skip，不假装通过）；
3. 原有的关键忽略项仍在名单上。
"""
from __future__ import annotations

import shutil
import subprocess
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
GITIGNORE = ROOT / ".gitignore"

# 这几条丢了会直接导致「把产物/虚拟环境/本地记忆/运行期数据提交进仓库」，属于硬底线
REQUIRED_RULES = ("dist/", ".venv/", ".workbuddy/", "preview/tmp_*", "data/")


def _rules() -> list[str]:
    """`.gitignore` 的有效规则行（去掉注释、空行与行尾空白）。"""
    lines = GITIGNORE.read_text(encoding="utf-8").splitlines()
    return [line.strip() for line in lines if line.strip() and not line.strip().startswith("#")]


def test_local_rule_file_is_ignored():
    """`AGENTS.md` 必须被忽略——它是本机私有规则，不该跟着仓库走。"""
    rules = _rules()
    assert "AGENTS.md" in rules, (
        "`.gitignore` 里没有 `AGENTS.md`，本机规则文件会被误提交；"
        f"当前规则：{[r for r in rules if 'AGENT' in r.upper()] or '（一条都没有）'}"
    )


def test_existing_critical_rules_survive():
    """新增规则不许顺手删掉既有底线项。"""
    rules = set(_rules())
    missing = [rule for rule in REQUIRED_RULES if rule not in rules]
    assert not missing, f"`.gitignore` 丢了这些关键规则：{missing}"


def test_git_actually_ignores_it():
    """让 git 自己认账：`git check-ignore --quiet AGENTS.md` 退出码必须为 0。"""
    git = shutil.which("git")
    if git is None:
        pytest.skip("本机没有 git，跳过实际生效校验")
    if not (ROOT / ".git").exists():
        pytest.skip("不在 git 仓库里，跳过实际生效校验")

    result = subprocess.run(
        [git, "-C", str(ROOT), "check-ignore", "--quiet", "AGENTS.md"],
        capture_output=True,
        text=True,
    )
    if result.returncode == 128:
        pytest.skip(f"git 无法读取该仓库：{result.stderr.strip()[:120]}")
    assert result.returncode == 0, (
        "`.gitignore` 写了 `AGENTS.md` 但 git 仍认为它可被跟踪（规则写错位置或写法无效）"
    )
