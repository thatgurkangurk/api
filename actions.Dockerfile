FROM debian:trixie-slim AS runtime

ARG TARGETARCH
ARG APP_VERSION=dev
ARG DATA_DIR=/app/data
ARG UID=65532
ARG GID=65532

ENV APP_VERSION=${APP_VERSION} \
    DATA_DIR=${DATA_DIR} \
    PORT=3000

RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    tzdata \
    && rm -rf /var/lib/apt/lists/*

RUN groupadd --gid "${GID}" api \
    && useradd --uid "${UID}" --gid "${GID}" --no-create-home --shell /usr/sbin/nologin api

RUN mkdir -p "${DATA_DIR}" /app \
    && chown -R "${UID}:${GID}" "${DATA_DIR}" /app

WORKDIR /app

COPY --chown="${UID}:${GID}" ./deploy-out/${TARGETARCH}/api /usr/local/bin/api

USER ${UID}:${GID}

HEALTHCHECK --interval=30s --timeout=3s --start-period=5s --retries=3 \
  CMD ["bash", "-c", "exec 3<>/dev/tcp/127.0.0.1/${PORT:-3000} && printf 'GET /health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n' >&3 && head -n 1 <&3 | grep -q '200'"]

ENTRYPOINT ["/usr/local/bin/api"]
