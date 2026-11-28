#!/usr/bin/env bash
# 探测某 npm 包的某版本是否已经发布成功。
#
# 为什么不用 `npm view <pkg>@<ver>`：
#   npm view 走的是「完整 packument」（GET /<encoded-pkg>，Accept: application/json），
#   该对象经 CDN 传播，publish 成功后可能数分钟才可见。实测 publish 返回 0.4 秒后
#   立即 npm view 得到 404，导致 CI 把一次成功的发布误判为失败。
# version 元数据端点（GET /<encoded-pkg>/<ver>）在 publish 事务落库后即刻返回 200，
# 与 tarball 一同生成，不受 packument CDN 传播延迟影响。
#
# 用法: npm-published.sh <pkg> <version>
# 退出码: 0 = 已发布（HTTP 200）；1 = 未发布 / 暂不可见 / 网络错误
set -uo pipefail

pkg="${1:?usage: npm-published.sh <pkg> <version>}"
ver="${2:?usage: npm-published.sh <pkg> <version>}"

# scoped 包名只需把 '/' 编码为 %2f；'@' 与 '-' 可原样留在路径中。
encoded="${pkg//\//%2f}"
url="https://registry.npmjs.org/${encoded}/${ver}"

code="$(curl -s -o /dev/null -w '%{http_code}' --max-time 20 "$url" 2>/dev/null || echo 000)"
if [ "$code" = "200" ]; then
  echo "published: ${pkg}@${ver}"
  exit 0
fi
echo "not published (HTTP ${code}): ${pkg}@${ver}"
exit 1
