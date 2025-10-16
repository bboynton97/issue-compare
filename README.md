# Issue Duplicate Detector

A self-hostable AI agent that automatically detects duplicate GitHub/GitLab issues using embeddings and LLM verification.

## Features

- 🤖 **AI-Powered Detection**: Uses sentence transformers and OpenAI for accurate duplicate detection
- 🚀 **High Performance**: Embedded Qdrant vector database with ONNX Runtime
- 🔒 **Secure**: Webhook signature verification and environment-based configuration
- 🐳 **Docker Ready**: Single-container deployment with multi-stage builds
- 📊 **Smart Scoring**: Composite similarity scoring with text, labels, and references

## Quick Start

1. **Clone and build**:
   ```bash
   git clone <repo-url>
   cd issue-duplicate-detector
   docker build -t issue-detector .
   ```

2. **Set up environment**:
   ```bash
   cp .env.example .env
   # Edit .env with your tokens
   ```

3. **Run with Docker**:
   ```bash
   docker-compose up -d
   ```

4. **Configure GitHub webhook**:
   - URL: `http://your-server:8000/webhook/github`
   - Events: `Issues`
   - Secret: Use the same value as `GITHUB_WEBHOOK_SECRET`

## Configuration

The service uses a combination of YAML config and environment variables:

- `config/config.yaml` - Default configuration
- Environment variables override YAML values
- Required secrets: `GITHUB_TOKEN`, `OPENAI_API_KEY`, `GITHUB_WEBHOOK_SECRET`

## Architecture

```
GitHub Webhook → Axum Server → Background Worker
                                      ↓
                                Generate Embedding (ONNX)
                                      ↓
                                Search Vector Store (Qdrant)
                                      ↓
                                OpenAI Verification
                                      ↓
                                Post Comment (if duplicate)
```

## Development

```bash
# Install dependencies
cargo build

# Run tests
cargo test

# Run locally
cargo run
```

## API Endpoints

- `GET /health` - Health check
- `POST /webhook/github` - GitHub webhook receiver
- `GET /api/stats` - Service statistics

## License

MIT
