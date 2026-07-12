FROM node:22-bookworm-slim

WORKDIR /app
COPY package.json package-lock.json ./
RUN npm ci
COPY . .

ENV VITE_PROXY_TARGET=http://backend:8000

EXPOSE 5173
CMD ["npm", "run", "dev"]
