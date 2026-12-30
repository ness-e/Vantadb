---
title: VantaDB Editor Integrations
kind: runbook
status: active
description: This guide explains how to integrate VantaDB with popular code editors and AI-assisted development environments using the Model Context Protocol (MCP)
tags: [vantadb, operations]
---

# VantaDB Editor Integrations

This guide explains how to integrate VantaDB with popular code editors and AI-assisted development environments using the Model Context Protocol (MCP).

## Overview

VantaDB provides a complete MCP server implementation that enables AI assistants in code editors to access persistent memory, perform hybrid vector and text search, and maintain context across sessions.

## Supported Editors

### Cursor

Cursor has native MCP support for AI assistants.

#### Configuration

Add to your Cursor configuration file (`~/.cursor/config.json`):

```json
{
  "mcpServers": {
    "vantadb": {
      "command": "vanta-cli",
      "args": ["server", "--mcp", "--db", "~/.vantadb"],
      "env": {
        "VANTADB_PATH": "~/.vantadb"
      }
    }
  }
}
```

#### Usage

Once configured, Cursor's AI assistant can:
- Store and retrieve project context
- Search through code documentation
- Maintain conversation history
- Access operational metrics

### VS Code

VS Code requires an MCP-compatible extension.

#### Prerequisites

1. Install an MCP-compatible extension (e.g., "MCP Client" or similar)
2. Ensure VantaDB server is installed

#### Configuration

Configure the MCP client extension:

```json
{
  "mcpServers": {
    "vantadb": {
      "command": "vanta-cli",
      "args": ["server", "--mcp", "--db", "${workspaceFolder}/.vantadb"],
      "cwd": "${workspaceFolder}"
    }
  }
}
```

#### Workspace-Specific Setup

For workspace-specific VantaDB instances:

```json
{
  "mcpServers": {
    "vantadb-workspace": {
      "command": "vanta-cli",
      "args": ["server", "--mcp", "--db", "${workspaceFolder}/.vantadb"],
      "cwd": "${workspaceFolder}"
    }
  }
}
```

### OpenCode

OpenCode supports MCP through its AI assistant features.

#### Configuration

```json
{
  "mcp": {
    "vantadb": {
      "type": "local",
      "command": ["vanta-cli", "server", "--mcp", "--db", "/absolute/path/to/.vantadb"],
      "environment": {
        "VANTADB_MCP_PROFILE": "brain",
        "VANTADB_STORAGE_PATH": "/absolute/path/to/.vantadb"
      },
      "enabled": true
    }
  }
}
```

> Matches the shape written by `vanta-cli mcp init --client opencode`
> (`src/cli_handlers/mcp_init.rs`): OpenCode uses the top-level `mcp` key
> (not `mcpServers`), `type: "local"`, array `command`, and `environment`.

### Claude Code

Claude Code (Anthropic's AI coding agent) supports MCP servers at project or user scope.

#### Configuration

Project-level `.mcp.json`, or register the server one-shot from the CLI:

```bash
claude mcp add vantadb -- vanta-cli server --mcp --db C:/Users/<you>/.vantadb
```

```json
{
  "mcpServers": {
    "vantadb": {
      "command": "vanta-cli",
      "args": ["server", "--mcp", "--db", "C:/Users/<you>/.vantadb"]
    }
  }
}
```

> Use an **absolute path** for `--db`: MCP clients spawn the server without a
> shell, so `~` arrives verbatim and the open fails ([docs/api/MCP.md](../../api/MCP.md)).

#### Automatic recall hooks

Claude Code hook templates (session-start recall, per-prompt recall,
pre-compact save-state, auto-capture on stop) live in
[`skills/vantadb-mcp/assets/hooks/claude/settings.example.json`](../../../skills/vantadb-mcp/assets/hooks/claude/settings.example.json);
merge them into `.claude/settings.json` (project) or `~/.claude/settings.json`
(user) — details in the hooks [README](../../../skills/vantadb-mcp/assets/hooks/README.md).
The launcher is `vanta-cli mcp-call` (0.8.0 train — v0.7.0 predates it).

### OpenClaw

> **⚠️ DRAFT** — Esta sección está pendiente de verificación contra el código real. OpenClaw no es un editor verificado.

OpenClaw integrates with MCP for AI-powered development.

#### Configuration

```yaml
mcp:
  servers:
    vantadb:
      command: vanta-cli
      args:
        - server
        - --mcp
        - --db
        - ~/.vantadb
```

### Devin

Devin (AI-powered IDE) supports MCP for persistent memory.

#### Configuration

```json
{
  "ai": {
    "memory": {
      "backend": "vantadb",
      "mcp": {
        "command": "vanta-cli",
        "args": ["server", "--mcp", "--db", "~/.vantadb"]
      }
    }
  }
}
```

### Antigravity

> **⚠️ DRAFT** — Esta sección está pendiente de verificación contra el código real. "Antigravity" no es un editor conocido.

Antigravity editor with AI features supports MCP.

#### Configuration

```toml
[mcp]
[mcp.servers](../../api/MCP.md)
name = "vantadb"
command = "vanta-cli"
args = ["server", "--mcp", "--db", "~/.vantadb"]
```

## Common Configuration Patterns

### Project-Level Memory

Configure VantaDB to store memory per project:

```json
{
  "mcpServers": {
    "vantadb-project": {
      "command": "vanta-cli",
      "args": ["server", "--mcp", "--db", "${workspaceFolder}/.vantadb"],
      "cwd": "${workspaceFolder}",
      "env": {
        "VANTADB_NAMESPACE": "project-${workspaceFolderBasename}"
      }
    }
  }
}
```

### Global Memory

Use a single global VantaDB instance across all projects:

```json
{
  "mcpServers": {
    "vantadb-global": {
      "command": "vanta-cli",
      "args": ["server", "--mcp", "--db", "~/.vantadb/global"],
      "env": {
        "VANTADB_NAMESPACE": "global"
      }
    }
  }
}
```

### Multi-Workspace Setup

Configure separate VantaDB instances for different workspaces:

```json
{
  "mcpServers": {
    "vantadb-workspace-1": {
      "command": "vanta-cli",
      "args": ["server", "--mcp", "--db", "${workspaceFolder}/.vantadb"],
      "cwd": "${workspaceFolder}",
      "condition": "workspaceFolder =~ /project1/"
    },
    "vantadb-workspace-2": {
      "command": "vanta-cli",
      "args": ["server", "--mcp", "--db", "${workspaceFolder}/.vantadb"],
      "cwd": "${workspaceFolder}",
      "condition": "workspaceFolder =~ /project2/"
    }
  }
}
```

## Available MCP Tools

When VantaDB is connected via MCP, the following tools are available to AI assistants:

### Memory Operations

- `memory_put` - Inserts or updates a memory record with payload, vector, and optional metadata
- `memory_get` - Retrieves a memory record by namespace and key
- `memory_delete` - Deletes a memory record by namespace and key
- `memory_list` - Lists memory records with optional pagination and metadata filters
- `memory_list_namespaces` - Lists all available namespaces (canonical; legacy `collection_list` is unlisted)

### Search Operations

- `memory_search` - Hybrid vector + text search with optional filters, distance metric, and explain (canonical; legacy `search_memory` is unlisted)
- `search_semantic` - Raw semantic vector search directly in the HNSW index

### Graph Operations

- `query_iql` - Executes an IQL statement (read structures, insert/mutate nodes providing semantic context)
- `get_node_neighbors` - Inspect neighbors or lineage of a node
- `inject_context` - Injects external state connecting it to a specific thread for subsequent consolidation
- `read_axioms` - Returns the active Devil's Advocate Axioms (Iron Axioms)

### Collection Operations

- `collection_stats` - Returns statistics for a namespace: record count, byte size, vector index info, creation time
- `collection_list` - Legacy alias (unlisted): lists collections with metadata including record count, vector index status, and creation time; use `memory_list_namespaces` for the canonical listing
- `collection_delete` - Deletes an entire namespace/collection and all its records (requires `confirm: "yes"`)

### Resources

- `metrics://` - Operational metrics (memory usage, HNSW stats, storage info)
- `memory://{namespace}/{key}` - Individual memory record
- `namespace://{namespace}` - Namespace contents

## Example Workflows

### Code Review Assistant

AI assistant can:
1. Store code review comments in VantaDB
2. Search for similar issues across projects
3. Maintain review history with metadata
4. Retrieve relevant context for new reviews

### Documentation Search

AI assistant can:
1. Index project documentation
2. Perform semantic search for relevant docs
3. Maintain versioned documentation history
4. Cross-reference related documentation

### Context-Aware Coding

AI assistant can:
1. Store project-specific preferences
2. Maintain coding style guidelines
3. Track architectural decisions
4. Retrieve relevant context for code generation

## Troubleshooting

### Connection Issues

**Problem**: Editor cannot connect to VantaDB MCP server

**Solutions**:
1. Verify VantaDB CLI is installed: `vanta-cli --version`
2. Check the command path in configuration
3. Ensure the database path is writable
4. Check editor logs for connection errors

### Permission Errors

**Problem**: VantaDB cannot write to database path

**Solutions**:
1. Ensure the directory exists and is writable
2. Check file system permissions
3. Use a different path with proper permissions
4. Run editor with appropriate user permissions

### Memory Issues

**Problem**: VantaDB consuming too much memory

**Solutions**:
1. Configure memory limit in `Config` (`memory_limit` / `VANTADB_MEMORY_LIMIT`)
2. Use namespace isolation to limit scope
3. Implement periodic cleanup of old memories
4. Adjust HNSW parameters for memory efficiency

## Performance Optimization

### Index Configuration

Optimize HNSW index for your workload:

```json
{
  "hnsw": {
    "m": 16,
    "ef_construction": 200,
    "ef_search": 50
  }
}
```

### Memory Limits

Configure appropriate memory limits:

```json
{
  "memory_limit_bytes": 512000000,
  "max_blocking_threads": 4
}
```

### Namespace Strategy

Use namespaces strategically:
- Per-project namespaces for project-specific memory
- Global namespace for shared preferences
- Session namespaces for temporary context

## Security Considerations

### Namespace Isolation

Use separate namespaces for different contexts to prevent cross-contamination.

### Read-Only Mode

For production deployments, consider read-only mode for AI assistants:

```json
{
  "read_only": true
}
```

### Access Control

Implement access control at the editor level:
- Restrict which projects can access global memory
- Use different VantaDB instances for different security levels
- Audit memory access logs

## Advanced Configuration

### Custom Tokenizer

> **⚠️ DRAFT** — Esta sección está pendiente de verificación contra el código real. No existe una API `advanced_tokenizer` en el MCP server.

Configure advanced tokenizer for better text search:

```json
{
  "advanced_tokenizer": {
    "language": "english",
    "stemming": true,
    "stopwords": true
  }
}
```

### Custom Metrics

> **⚠️ DRAFT** — Esta sección está pendiente de verificación contra el código real. No existen las opciones `enable_hnsw_stats`, `enable_storage_stats`, `enable_query_stats` en el MCP server real.

Configure custom operational metrics:

```json
{
  "metrics": {
    "enable_hnsw_stats": true,
    "enable_storage_stats": true,
    "enable_query_stats": true
  }
}
```

## Migration Guide

### From Other Memory Backends

Migrating from other memory backends to VantaDB:

1. Export existing memories
2. Transform to VantaDB format
3. Import using `memory_put` tool
4. Verify search functionality
5. Update editor configuration

### Version Upgrades

When upgrading VantaDB:
1. Backup existing database
2. Update VantaDB server
3. Test MCP connectivity
4. Verify existing memories
5. Update configuration if needed

## Support

For issues with editor integrations:
- GitHub Issues: https://github.com/your-org/vantadb/issues
- Documentation: https://docs.vantadb.io
- MCP Protocol: https://modelcontextprotocol.io

## Contributing

To add support for additional editors:
1. Test MCP compatibility
2. Document configuration steps
3. Provide example configurations
4. Submit a pull request with documentation
