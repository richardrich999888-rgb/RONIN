FROM python:3.12-slim

WORKDIR /app

COPY pyproject.toml .
COPY neca/ neca/

RUN pip install --no-cache-dir -e ".[test]"

ENV NECA_PORT=8087
EXPOSE 8087

HEALTHCHECK --interval=10s --timeout=5s --retries=5 \
    CMD python -c "import urllib.request; urllib.request.urlopen('http://localhost:8087/health')"

CMD ["python", "-m", "neca.main"]
