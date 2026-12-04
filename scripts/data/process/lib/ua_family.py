"""Minimal user-agent OS/browser family helpers matching `user_agents` for our log UAs."""

from __future__ import annotations

from user_agents import parse


def ua_os_browser(user_agent_string: str, *, unknown: str = "unknown") -> tuple[str, str]:
    ua = parse(user_agent_string or "")
    device = ua.os.family or unknown
    browser = ua.browser.family or unknown
    return device, browser
