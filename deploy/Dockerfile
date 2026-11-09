FROM ubuntu:24.04
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates libssl3t64 curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --uid 10001 --create-home --shell /usr/sbin/nologin app
WORKDIR /app
COPY bundle/ /app/
RUN chmod -R a+rX /app && chmod 755 /app/server && mkdir -p /data/core /data/portfolio && chown -R app:app /data
USER app
ENV IP=0.0.0.0 PORT=8080 NUMAMATSU_DATA_DIR=/data/core NUMAMATSU_PORTFOLIO_DATA_DIR=/data/portfolio
EXPOSE 8080
HEALTHCHECK --interval=15s --timeout=5s --start-period=45s --retries=4 \
    CMD curl --fail --silent http://127.0.0.1:8080/ >/dev/null || exit 1
CMD ["/app/server"]
