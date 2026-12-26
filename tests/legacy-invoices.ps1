param([Parameter(Mandatory)][string]$Binary,[Parameter(Mandatory)][string]$Dump)
$ErrorActionPreference='Stop'
$uri=[uri]((Get-Content "$PSScriptRoot\..\.env" | Where-Object {$_ -match '^DATABASE_URL='}) -replace '^DATABASE_URL=','').Trim('"')
if($uri.Host -ne '127.0.0.1' -or $uri.Port -lt 1){ throw 'Expected local PostgreSQL' }
$login=$uri.UserInfo.Split(':',2)
$env:PGHOST=$uri.Host
$env:PGPORT=$uri.Port
$env:PGUSER=$login[0]
$env:PGPASSWORD=[uri]::UnescapeDataString($login[1])
$pg='C:\Program Files\PostgreSQL\18\bin'
$test='erp_restore_'+[guid]::NewGuid().ToString('N')
function Run($exe){
    & "$pg\$exe.exe" @args
    if($LASTEXITCODE){throw "$exe failed"}
}
function Sql($statement){Run psql -X -w -At -v ON_ERROR_STOP=1 -d $test -c $statement}
Run createdb -w -T template0 $test
try{
    Run pg_restore -w --exit-on-error --no-owner --no-privileges -d $test $Dump
    if((Sql "SELECT to_regclass('tax_codes') IS NULL") -ne 't'){throw 'Supply a pre-000021 backup'}
    Sql @'
DO $$
DECLARE
    party_id bigint;
    so bigint;
    line bigint;
    invoice bigint;
    voucher bigint;
    move bigint;
    item bigint;
BEGIN
    SELECT min(id) INTO item FROM inventory_items;
    INSERT INTO entities(name,kind,created_at,updated_at) VALUES('Restore QA','customer',now(),now()) RETURNING id INTO party_id;
    INSERT INTO sales_orders(entity_id,order_number,status,order_date,created_at,updated_at) VALUES(party_id,'Restore QA','fulfilled',current_date,now(),now()) RETURNING id INTO so;
    INSERT INTO sales_order_items(sales_order_id,inventory_item_id,quantity,delivered,unit_price,created_at,updated_at) VALUES(so,item,10,10,10,now(),now()) RETURNING id INTO line;
    INSERT INTO inventory_movements(inventory_item_id,kind,quantity,source,document_id,line_id,created_at,updated_at) VALUES(item,'out',10,'sale',so,line,now(),now()) RETURNING id INTO move;
    INSERT INTO trade_documents(sale_id,entity_id,kind,quantity,price,discount,rate,net,tax,due,party,company,product,actor_id)
      VALUES(line,party_id,'invoice',10,10,0,5,100,5,current_date,'Buyer','QA','A',2) RETURNING id INTO invoice;
    INSERT INTO trade_documents(sale_id,entity_id,kind,quantity,price,discount,rate,net,tax,due,party,company,product,actor_id,original_id,movement_id)
      VALUES(line,party_id,'note',2,10,0,5,20,1,current_date,'Buyer','QA','A',2,invoice,NULL),
            (line,party_id,'return',2,0,0,0,0,0,current_date,'Buyer','QA','A',2,NULL,move);
    INSERT INTO posting_accounts SELECT 'cash',min(id) FROM accounts;
    INSERT INTO treasury_vouchers(reference,kind,entity_id,fund,amount,entry_date,description,actor_id)
      VALUES('Restore QA','receipt',party_id,'cash',30,current_date,'Restore',2) RETURNING id INTO voucher;
    INSERT INTO voucher_allocations VALUES(voucher,invoice,30);
END $$;
'@
    $verify=@'
SELECT (SELECT jsonb_agg(to_jsonb(b) ORDER BY b.id) FROM invoice_balances b),
       (SELECT jsonb_agg(to_jsonb(a)) FROM voucher_allocations a),
       (SELECT jsonb_agg(to_jsonb(j) ORDER BY j.id) FROM journal_entry_lines j),
       (SELECT jsonb_agg(to_jsonb(d)-'header_id'-'tax_date'-'breakdown'-'supplier_ref'-'classification' ORDER BY d.id) FROM trade_documents d);
'@
    $before=Sql $verify
    $restored=[UriBuilder]::new($uri)
    $restored.Path="/$test"
    $env:DATABASE_URL=$restored.Uri.AbsoluteUri
    & $Binary migrate
    if($LASTEXITCODE -or (Sql $verify) -ne $before){throw 'Legacy document migration mismatch'}
    if((Sql "SELECT count(*) FROM invoice_balances b JOIN trade_documents d USING(id) WHERE d.header_id=d.id AND d.classification='legacy' AND b.balance=54") -ne '1'){throw 'Expected 54.000 open'}
    'Historical invoice, note, return, payment allocation and journal comparison passed.'
}finally{Run dropdb -w $test}
