Build a self-hostable, open-source AI agent in **Rust** that automatically detects duplicate GitHub/GitLab issues using embeddings and LLM verification.

## What to Build

A Rust service that:
1. Receives GitHub issue webhooks
2. Generates semantic embeddings for the issue
3. Searches for similar existing issues in a vector database
4. Sends top matches to OpenAI for verification
5. Posts a comment if duplicates are found

## Tech Stack

- **Language:** Rust 1.75+ 
- **Web Framework:** Axum
- **Vector Store:** Qdrant (embedded in-process)
- **ML/Embeddings:** ONNX Runtime for Rust
- **GitHub API:** octocrab crate
- **OpenAI API:** async-openai crate
- **Async Runtime:** Tokio
- **Deployment:** Docker with multi-stage builds

## Architecture

```
GitHub Webhook → Axum Server → Background Worker
                                      ↓
                                Generate Embedding (ONNX)
                                      ↓
                                Search In-Memory Vector Store (Qdrant embedded)
                                      ↓
                                OpenAI Verification (LLM confirms)
                                      ↓
                                Post Comment (if duplicate)
                                      ↓
                                Store in Vector DB (persists to disk)
```

## Project Structure

Create a standard Rust workspace:

```
issue-duplicate-detector/
├── Cargo.toml
├── Dockerfile
├── README.md
├── config/
│   └── config.yaml
├── data/                    # Qdrant storage directory (persisted)
├── models/
│   └── all-MiniLM-L6-v2.onnx  # Pre-converted embedding model
├── src/
│   ├── main.rs              # Entry point, Axum server setup
│   ├── lib.rs               # Library root
│   ├── config.rs            # Load config from env/yaml
│   ├── api/                 # HTTP handlers
│   │   ├── mod.rs
│   │   ├── webhooks.rs      # POST /webhook/github
│   │   ├── health.rs        # GET /health
│   │   └── stats.rs         # GET /api/stats
│   ├── github/              # GitHub API wrapper
│   │   ├── mod.rs
│   │   ├── client.rs        # octocrab wrapper
│   │   └── models.rs        # Issue structs
│   ├── processing/          # Core logic
│   │   ├── mod.rs
│   │   ├── embedder.rs      # ONNX Runtime for embeddings
│   │   ├── similarity.rs    # Cosine similarity + scoring
│   │   ├── llm_verifier.rs  # OpenAI duplicate check
│   │   └── worker.rs        # Background task processor
│   ├── storage/             # Data persistence
│   │   ├── mod.rs
│   │   └── vector_store.rs  # Embedded Qdrant operations
│   └── models.rs            # Shared structs (IssueData, etc.)
└── tests/
    └── integration.rs
└── tests/
    └── integration.rs
```

## Key Implementation Requirements

### 1. Webhook Handler
- Verify GitHub webhook signatures (HMAC-SHA256)
- Parse `issues.opened` and `issues.reopened` events
- Extract: title, body, labels, number, state
- Send to background worker via tokio mpsc channel
- Return 200 OK immediately (don't block webhook)

### 2. Embedder (ONNX Runtime)
- Load pre-converted sentence-transformers model (all-MiniLM-L6-v2)
- Use `tokenizers` crate for text tokenization
- Use `ort` crate (ONNX Runtime) for inference
- Input: `title + body + labels` concatenated
- Output: 384-dimensional float vector
- Mean pooling over token embeddings

### 3. Vector Store (Embedded Qdrant)
- Use Qdrant in **embedded mode** (runs in-process, no separate service)
- Initialize with `Qdrant::new("./data")` - persists to disk
- Create collection on startup if it doesn't exist
- Store vectors + metadata as JSON payloads
- All operations are in-memory with automatic disk persistence

### 3. Similarity Search
- Query embedded Qdrant with issue embedding
- Return top 5 most similar issues
- Calculate composite score:
  - Text similarity: 60% (cosine similarity of embeddings)
  - Label overlap: 25% (Jaccard index)
  - References: 15% (if both mention same issue numbers)
- Filter results above 0.65 threshold

### 4. LLM Verification
- Send top 3-5 candidates to OpenAI (gpt-4o-mini)
- Prompt includes: both issue titles, bodies, labels
- Request structured JSON response:
  ```json
  {
    "is_duplicate": bool,
    "confidence": 0-100,
    "reasoning": "explanation",
    "recommendation": "action"
  }
  ```
- Only notify if `is_duplicate: true`

### 5. Notification
- Post GitHub comment using octocrab
- Template:
  ```markdown
  🤖 **Potential Duplicate Issue**
  
  This appears to be a duplicate of #123 (closed)
  
  **AI Analysis (95% confidence):**
  Both issues describe the same authentication bug...
  
  **Recommendation:** Close as duplicate
  ```

### 6. Data Storage (Embedded Qdrant)
- Initialize Qdrant in embedded mode:
  ```rust
  use qdrant_client::Qdrant;
  let qdrant = Qdrant::from_url("file://./data").build()?;
  ```
- Persists to `./data` directory automatically
- Store embeddings as vectors in collection
- Store issue metadata as JSON payload alongside vectors:
  ```json
  {
    "issue_number": 123,
    "title": "Bug in auth",
    "body": "...",
    "labels": ["bug", "auth"],
    "state": "open",
    "author": "user",
    "created_at": "2024-01-01T00:00:00Z"
  }
  ```
- Query by vector similarity, filter by metadata (state, labels)
- Store LLM verification results in payload as well for audit trail

### 7. Background Worker
- Use tokio mpsc channel to receive tasks
- Single worker task processes issues sequentially
- Flow: embed → search → verify → notify → store in embedded Qdrant
- Log errors but don't crash on failures
- All data persists automatically to disk

## Configuration (config.yaml)

```yaml
github:
  token: "${GITHUB_TOKEN}"
  repo: "owner/repo"
  webhook_secret: "${GITHUB_WEBHOOK_SECRET}"

openai:
  api_key: "${OPENAI_API_KEY}"
  model: "gpt-4o-mini"
  temperature: 0.1
  max_candidates: 5

similarity:
  threshold: 0.65
  weights:
    text: 0.6
    labels: 0.25
    references: 0.15

filtering:
  exclude_labels: ["wontfix", "invalid"]
  lookback_days: 365
  include_closed: true

storage:
  data_dir: "./data"  # Qdrant embedded storage directory
```

**Note:** Everything runs in a single process. Qdrant runs embedded (in-process) and persists to `./data` directory.

## Data Storage with Embedded Qdrant

```rust
// Initialize in main.rs
use qdrant_client::Qdrant;

let qdrant = Qdrant::from_url("file://./data")
    .build()
    .await?;

// Create collection if not exists
qdrant.create_collection(/* ... */).await?;
```

**Point Structure:**
```rust
PointStruct {
    id: issue_number,  // e.g., 123
    vector: [0.1, 0.2, ...],  // 384-dim embedding
    payload: {
        "issue_number": 123,
        "title": "Auth bug",
        "body": "...",
        "labels": ["bug"],
        "state": "open",
        "author": "user",
        "created_at": "2024-01-01T00:00:00Z",
        "repo": "owner/repo",
        "verifications": [  // LLM check history
            {
                "candidate": 45,
                "is_duplicate": true,
                "confidence": 95,
                "reasoning": "...",
                "checked_at": "2024-01-02T00:00:00Z"
            }
        ]
    }
}
```

**Querying:**
- Vector similarity search (top K)
- Filter by payload: `state = "open"`, `created_at > date`, etc.

## Key Cargo Dependencies

```toml
[dependencies]
# Web server
axum = "0.7"
tokio = { version = "1", features = ["full"] }
tower-http = { version = "0.5", features = ["trace"] }

# Serialization
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"

# Vector database (embedded, runs in-process)
qdrant-client = { version = "1.7", features = ["local"] }

# ML/Embeddings
ort = "2.0"           # ONNX Runtime
tokenizers = "0.15"   # HuggingFace tokenizers
ndarray = "0.15"      # Arrays for tensors

# APIs
octocrab = "0.34"     # GitHub API
async-openai = "0.18" # OpenAI API

# Config & env
config = "0.14"
dotenvy = "0.15"

# Error handling
anyhow = "1.0"
thiserror = "1.0"

# Logging
tracing = "0.1"
tracing-subscriber = "0.3"

# Crypto (webhook signatures)
hmac = "0.12"
sha2 = "0.10"
hex = "0.4"
```

## Docker Setup

- Stage 1: Build dependencies (cached layer)
- Stage 2: Build app
- Stage 3: Runtime with minimal debian-slim
- Copy binary + models + create data directory
- Mount volume for `./data` directory (Qdrant storage)
- Expose port 8000

docker-compose.yml:**
```yaml
version: '3.8'
services:
  app:
    build: .
    ports:
      - "8000:8000"
    volumes:
      - ./data:/app/data  # Persist Qdrant data
    environment:
      - GITHUB_TOKEN=${GITHUB_TOKEN}
      - OPENAI_API_KEY=${OPENAI_API_KEY}
```

## ONNX Model Setup

Before building, convert the sentence-transformers model to ONNX:

```python
# One-time setup script (run with Python)
from optimum.onnxruntime import ORTModelForFeatureExtraction
from transformers import AutoTokenizer

model = ORTModelForFeatureExtraction.from_pretrained(
    "sentence-transformers/all-MiniLM-L6-v2",
    export=True
)
tokenizer = AutoTokenizer.from_pretrained("sentence-transformers/all-MiniLM-L6-v2")

model.save_pretrained("models")
tokenizer.save_pretrained("models")
```

Include the `.onnx` and `tokenizer.json` files in the Docker image.

## Implementation Guidelines

### Performance
- Use async/await throughout (tokio)
- Reuse ONNX session and tokenizer (Arc wrappers)
- Single worker to avoid race conditions
- Channel buffer size: 100 tasks
- Qdrant is in-memory (disk-backed) - very fast queries

### Error Handling
- Use `anyhow::Result` for application errors
- Use `thiserror` for custom error types
- Log errors with `tracing::error!`
- Don't crash on individual issue failures
- Retry OpenAI calls with exponential backoff

### Security
- Verify webhook signatures (constant-time comparison)
- Use environment variables for secrets
- No secrets in config files
- Validate all input from webhooks

### Logging
- Use `tracing` with structured fields
- Log levels: info, warn, error
- Include issue numbers in logs
- Log LLM token usage for cost tracking

### Testing
- Unit tests for similarity calculations
- Integration tests for webhook handling
- Mock OpenAI responses in tests
- Test ONNX inference separately

## Success Criteria

Build a system that:
- ✅ Receives GitHub webhooks and validates signatures
- ✅ Generates embeddings using ONNX Runtime
- ✅ Searches embedded Qdrant for similar issues
- ✅ Verifies with OpenAI (gpt-4o-mini)
- ✅ Posts comments only when LLM confirms duplicate
- ✅ Processes issues in <60 seconds end-to-end
- ✅ Handles errors gracefully without crashing
- ✅ Builds to a Docker image <100MB
- ✅ Uses <200MB RAM total (including Qdrant)
- ✅ Runs in a **single container/pod**

## Development Workflow

1. **Phase 1:** Set up Axum server + webhook endpoint (just log payloads)
2. **Phase 2:** Add ONNX embedding generation + basic tests
3. **Phase 3:** Integrate embedded Qdrant for vector storage
4. **Phase 4:** Add OpenAI verification
5. **Phase 5:** Implement GitHub comment posting
6. **Phase 6:** Polish error handling, logging, Docker

**Start by scaffolding the project with `cargo new`, setting up Axum with a basic health check endpoint, then gradually add each component. Use Qdrant in embedded mode (`file://./data`) - no separate service needed. This is the simplest possible architecture: one container, one process, everything included.**