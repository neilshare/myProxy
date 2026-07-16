# myProxy - Agent Memory Root

This project uses Hierarchical Agent Memory (HAM). Do not keep re-reading the whole repository, instead load the scoped CLAUDE.md files depending on what you are working on.

## Context Routing

- **Frontend Components**: `src/components/CLAUDE.md`
- **Frontend Pages**: `src/pages/CLAUDE.md` 
- **Frontend Stores**: `src/store/CLAUDE.md`
- **Frontend i18n**: `src/i18n/CLAUDE.md`
- **Frontend Styles**: `src/styles/CLAUDE.md`
- **Rust Backend**: `src-tauri/src/CLAUDE.md`

## Project Info
- stack: Tauri v2 + React 19 + TypeScript + sing-box

## Agent Memory System

### Before Working
- Read this file for global context, then read the target directory's CLAUDE.md before changes
- If this file has a ## Context Routing section, use it to find the right subdirectory CLAUDE.md
- Check .memory/decisions.md before architectural changes
- Check .memory/patterns.md before implementing common functionality
- Check if audit is due: if 14+ days or 10+ sessions since last audit in .memory/audit-log.md, suggest running one

### During Work
- Create CLAUDE.md in any new directory you create

### After Work
- Update relevant CLAUDE.md if conventions changed
- Log decisions to .memory/decisions.md (ADR format)
- Log patterns to .memory/patterns.md
- Uncertain inferences → .memory/inbox.md (never canonical files)

### Safety
- Never record secrets, API keys, or user data
- Never overwrite decisions — mark as [superseded]
- Never promote from inbox without user confirmation
