FROM caddy:2-alpine
COPY Caddyfile /etc/caddy/Caddyfile
COPY web /srv
EXPOSE 8080
