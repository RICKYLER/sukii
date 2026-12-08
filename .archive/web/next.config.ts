import type { NextConfig } from "next";

const isExport = process.env.STATIC_EXPORT === "true";

const config: NextConfig = {
  devIndicators: false,
  ...(isExport
    ? {
      output: "export",
      images: { unoptimized: true },
    }
    : {
      async rewrites() {
        return [
          {
            source: "/api/:path*",
            destination: `${process.env.API_INTERNAL_URL || "http://127.0.0.1:8080"}/api/:path*`,
          },
        ];
      },
    }),
};

export default config;
