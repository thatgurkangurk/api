FROM debian:trixie-slim AS runtime

ARG TARGETARCH

RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    tzdata && \
    rm -rf /var/lib/apt/lists/*

WORKDIR /alter

ARG APP_VERSION
ENV APP_VERSION=$APP_VERSION
ARG DATA_DIR="/app/data"

ARG UID=1000
ARG GID=1000

RUN groupadd -g ${GID} api && \
    useradd -u ${UID} -g api -s /usr/sbin/nologin api

RUN mkdir -p /app/data && chown api:api /app/data

COPY ./deploy-out/${TARGETARCH}/api /usr/local/bin/api

USER api

ENTRYPOINT ["/usr/local/bin/api"]
