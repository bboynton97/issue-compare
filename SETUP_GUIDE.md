# PR Compare Setup Guide

This guide will walk you through building and hosting the PR Compare application (Issue Duplicate Detector) and configuring it to monitor your GitHub repository.

## Prerequisites

- Docker and Docker Compose installed
- Python 3.8+ (for model setup)
- GitHub repository with admin access
- OpenAI API key
- GitHub Personal Access Token

## Step 1: Clone and Prepare the Repository

```bash
# Clone the repository
git clone <your-repo-url>
cd pr-compare

# Create necessary directories
mkdir -p models data
```

## Step 2: Set Up the AI Model

The application uses a sentence transformer model for generating embeddings. You need to convert it to ONNX format first:

```bash
# Install Python dependencies
pip install optimum[onnxruntime] transformers

# Run the model setup script
python setup_model.py
```

This will download and convert the `all-MiniLM-L6-v2` model to ONNX format, saving it in the `models/` directory.

## Step 3: Configure Environment Variables

```bash
# Copy the example environment file
cp env.example .env

# Edit the .env file with your actual values
nano .env
```

Required environment variables:

```bash
# GitHub Configuration
GITHUB_TOKEN=ghp_your_github_personal_access_token_here
GITHUB_WEBHOOK_SECRET=your_random_webhook_secret_here
ISSUE_DETECTOR_GITHUB_REPO=your-username/your-repo-name

# OpenAI Configuration
OPENAI_API_KEY=sk-your_openai_api_key_here
```

### Getting Your GitHub Token

1. Go to GitHub Settings → Developer settings → Personal access tokens → Tokens (classic)
2. Click "Generate new token (classic)"
3. Select scopes: `repo`, `read:org`, `write:discussion`
4. Copy the generated token

### Getting Your OpenAI API Key

1. Go to [OpenAI Platform](https://platform.openai.com/api-keys)
2. Create a new API key
3. Copy the key (starts with `sk-`)

## Step 4: Build the Docker Image

```bash
# Build the Docker image
docker build -t pr-compare .

# Verify the build was successful
docker images | grep pr-compare
```

## Step 5: Run the Application

### Option A: Using Docker Compose (Recommended)

```bash
# Start the application
docker-compose up -d

# Check logs
docker-compose logs -f

# Check health status
curl http://localhost:8000/health
```

### Option B: Using Docker Run

```bash
# Run the container
docker run -d \
  --name pr-compare \
  -p 8000:8000 \
  -v $(pwd)/data:/app/data \
  -v $(pwd)/models:/app/models \
  --env-file .env \
  --restart unless-stopped \
  pr-compare

# Check logs
docker logs -f pr-compare
```

## Step 6: Configure GitHub Webhook

1. Go to your GitHub repository
2. Navigate to Settings → Webhooks
3. Click "Add webhook"
4. Configure the webhook:
   - **Payload URL**: `http://your-server-ip:8000/webhook/github`
   - **Content type**: `application/json`
   - **Secret**: Use the same value as `GITHUB_WEBHOOK_SECRET` in your `.env` file
   - **Which events**: Select "Issues" only
   - **Active**: Check this box
5. Click "Add webhook"

### For Production Deployment

If you're deploying to a server with a domain:

- **Payload URL**: `https://your-domain.com/webhook/github`
- Make sure your server has SSL/TLS configured
- Ensure port 8000 is accessible (or configure reverse proxy)

## Step 7: Test the Setup

1. Create a test issue in your repository
2. Check the application logs to see if the webhook was received:
   ```bash
   docker-compose logs -f
   ```
3. Create another similar issue to test duplicate detection
4. The application should automatically comment on the second issue if it detects a duplicate

## Step 8: Monitor and Maintain

### Health Checks

```bash
# Check application health
curl http://localhost:8000/health

# Check statistics
curl http://localhost:8000/api/stats
```

### Logs

```bash
# View real-time logs
docker-compose logs -f

# View recent logs
docker-compose logs --tail=100
```

### Updates

To update the application:

```bash
# Pull latest changes
git pull

# Rebuild the image
docker build -t pr-compare .

# Restart the service
docker-compose down
docker-compose up -d
```

## Configuration Options

You can customize the application behavior by modifying `config/config.yaml` or using environment variables:

### Similarity Threshold
```bash
# In .env file
ISSUE_DETECTOR_SIMILARITY_THRESHOLD=0.65
```

### OpenAI Model
```bash
# In .env file
ISSUE_DETECTOR_OPENAI_MODEL=gpt-4o-mini
ISSUE_DETECTOR_OPENAI_TEMPERATURE=0.1
```

### Filtering Options
```yaml
# In config/config.yaml
filtering:
  exclude_labels: ["wontfix", "invalid"]
  lookback_days: 365
  include_closed: true
```

## Troubleshooting

### Common Issues

1. **Webhook not receiving events**:
   - Check GitHub webhook configuration
   - Verify the webhook URL is accessible
   - Check firewall settings

2. **Model not found**:
   - Ensure you ran `python setup_model.py`
   - Check that `models/` directory contains the required files

3. **Permission denied**:
   - Verify GitHub token has correct scopes
   - Check repository permissions

4. **OpenAI API errors**:
   - Verify API key is correct
   - Check API usage limits

### Debug Mode

To enable debug logging:

```bash
# Add to .env file
RUST_LOG=debug
```

### Data Persistence

The application stores vector embeddings in the `data/` directory. This directory is mounted as a volume to persist data across container restarts.

## Security Considerations

1. **Environment Variables**: Never commit `.env` files to version control
2. **Webhook Secret**: Use a strong, random secret for webhook verification
3. **Network Security**: Consider using a reverse proxy (nginx/traefik) for production
4. **API Keys**: Rotate GitHub and OpenAI keys regularly

## Production Deployment

For production deployment, consider:

1. **Reverse Proxy**: Use nginx or traefik for SSL termination
2. **Monitoring**: Set up monitoring and alerting
3. **Backups**: Regular backups of the `data/` directory
4. **Scaling**: Consider horizontal scaling for high-traffic repositories

## Support

If you encounter issues:

1. Check the logs: `docker-compose logs -f`
2. Verify configuration: `curl http://localhost:8000/health`
3. Test webhook manually: `curl -X POST http://localhost:8000/webhook/github`
4. Check GitHub webhook delivery logs in your repository settings

## API Endpoints

- `GET /health` - Health check
- `POST /webhook/github` - GitHub webhook receiver
- `GET /api/stats` - Service statistics

The application will automatically process new issues and detect duplicates using AI-powered similarity matching.
