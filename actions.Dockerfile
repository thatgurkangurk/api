FROM debian:trixie-slim AS ffmpeg-builder

RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    curl \
    tar \
    xz-utils \
    && rm -rf /var/lib/apt/lists/*

ARG TARGETARCH
ARG FFMPEG_VERSION=9.1

ENV TARGETARCH=${TARGETARCH}
ENV FFMPEG_VERSION=${FFMPEG_VERSION}

RUN case "${TARGETARCH}" in \
      "amd64") ARCH_NAME="64" ;; \
      "arm64") ARCH_NAME="arm64" ;; \
      *) echo "Unsupported architecture: ${TARGETARCH}" && exit 1 ;; \
    esac && \
    URL="https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/download/latest/ffmpeg-n${FFMPEG_VERSION}-latest-linux${ARCH_NAME}-lgpl-${FFMPEG_VERSION}.tar.xz" && \
    echo "Fetching: ${URL}" && \
    curl -fsSL "${URL}" -o /tmp/ffmpeg.tar.xz && \
    mkdir -p /tmp/extracted /tmp/ffmpeg-licenses && \
    tar -xJf /tmp/ffmpeg.tar.xz -C /tmp/extracted --strip-components=1 && \
    /tmp/extracted/bin/ffmpeg -buildconf | grep -q -- '--enable-gpl' && { echo "Unexpected GPL build flag"; exit 1; } || true && \
    mv /tmp/extracted/bin/ffmpeg /usr/local/bin/ffmpeg && \
    mv /tmp/extracted/bin/ffprobe /usr/local/bin/ffprobe && \
    find /tmp/extracted -maxdepth 3 -type f \( -iname "*license*" -o -iname "*copying*" -o -iname "*readme*" \) -print0 | \
      while IFS= read -r -d '' f; do \
        rel="${f#/tmp/extracted/}"; \
        flat="${rel//\//__}"; \
        cp -f "$f" "/tmp/ffmpeg-licenses/${flat}"; \
      done && \
    rm -rf /tmp/extracted /tmp/ffmpeg.tar.xz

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

RUN if ! getent group "${GID}" >/dev/null; then groupadd --gid "${GID}" api; fi && \
    if ! getent passwd "${UID}" >/dev/null; then \
        useradd --uid "${UID}" --gid "${GID}" --no-create-home --shell /usr/sbin/nologin api; \
    fi

RUN mkdir -p "${DATA_DIR}" /app /usr/share/doc/ffmpeg-lgpl \
    && chown -R "${UID}:${GID}" "${DATA_DIR}" /app

WORKDIR /app

COPY --from=ffmpeg-builder /usr/local/bin/ffmpeg /usr/local/bin/ffmpeg
COPY --from=ffmpeg-builder /usr/local/bin/ffprobe /usr/local/bin/ffprobe
COPY --from=ffmpeg-builder /tmp/ffmpeg-licenses/ /usr/share/doc/ffmpeg-lgpl/
COPY --chown="${UID}:${GID}" ./deploy-out/${TARGETARCH}/api /usr/local/bin/api

USER ${UID}:${GID}

EXPOSE 3000

HEALTHCHECK --interval=30s --timeout=3s --start-period=5s --retries=3 \
  CMD ["bash", "-c", "exec 3<>/dev/tcp/127.0.0.1/${PORT:-3000} && printf 'GET /health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n' >&3 && head -n 1 <&3 | grep -q '200'"]

ENTRYPOINT ["/usr/local/bin/api"]
