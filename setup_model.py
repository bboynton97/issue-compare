#!/usr/bin/env python3
"""
One-time setup script to convert sentence-transformers model to ONNX format.
Run this before building the Docker image.

Requirements:
    pip install optimum[onnxruntime] transformers

Usage:
    python setup_model.py
"""

import os
from optimum.onnxruntime import ORTModelForFeatureExtraction
from transformers import AutoTokenizer

def main():
    print("Setting up ONNX model for issue duplicate detector...")
    
    # Create models directory
    os.makedirs("models", exist_ok=True)
    
    # Download and convert the model
    model_name = "sentence-transformers/all-MiniLM-L6-v2"
    print(f"Downloading and converting {model_name}...")
    
    # Convert model to ONNX
    model = ORTModelForFeatureExtraction.from_pretrained(
        model_name,
        export=True
    )
    
    # Save ONNX model
    model.save_pretrained("models")
    print("ONNX model saved to models/")
    
    # Download and save tokenizer
    tokenizer = AutoTokenizer.from_pretrained(model_name)
    tokenizer.save_pretrained("models")
    print("Tokenizer saved to models/")
    
    # Verify files exist
    required_files = [
        "models/model.onnx",
        "models/tokenizer.json",
        "models/tokenizer_config.json"
    ]
    
    for file_path in required_files:
        if os.path.exists(file_path):
            print(f"✓ {file_path}")
        else:
            print(f"✗ {file_path} - MISSING!")
    
    print("\nModel setup complete!")
    print("You can now build the Docker image with: docker build -t issue-detector .")

if __name__ == "__main__":
    main()
