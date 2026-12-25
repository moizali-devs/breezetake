# For test.sh and update.sh, which read this file: makes this Mac believe that github.com is server.py here, because the
# app has no setting for where its updates and songs come from. They set `here`, `work` and `out` first.
site="$work/site"
fake_github() { # call it once, after the real GitHub is not needed any more
  mkdir "$site"; echo fine > "$site/mode"; touch "$site/requests.log"
  cat > "$work/cert.conf" <<'CONF'
[req]
distinguished_name = name
x509_extensions = site
prompt = no
[name]
CN = Breezetake test
[site]
subjectAltName = DNS:github.com
basicConstraints = critical,CA:TRUE
keyUsage = critical,digitalSignature,keyCertSign
extendedKeyUsage = serverAuth
CONF
  openssl req -x509 -newkey rsa:2048 -nodes -days 30 -config "$work/cert.conf" -keyout "$work/key.pem" -out "$work/cert.pem" 2>/dev/null
  sudo security authorizationdb write com.apple.trust-settings.admin allow 2>/dev/null
  sudo security add-trusted-cert -d -r trustRoot -k /Library/Keychains/System.keychain "$work/cert.pem"
  echo "127.0.0.1 github.com" | sudo tee -a /etc/hosts >/dev/null; sudo dscacheutil -flushcache; sudo killall -HUP mDNSResponder
}
serve() { sudo python3 "$here/server.py" "$site" 443 "$work/cert.pem" "$work/key.pem" 2>"$out/server.txt" & sleep 2; }
stop_serving() { sudo pkill -f server.py; sleep 1; }
mode() { echo "$1" > "$site/mode"; }
real_github() { stop_serving; sudo sed -i '' '/127.0.0.1 github.com/d' /etc/hosts; sudo dscacheutil -flushcache; }
