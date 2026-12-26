export type EntityKind = 'customer' | 'supplier' | 'both';

export type AccountKind = 'asset' | 'liability' | 'equity' | 'revenue' | 'expense';

export type EntryKind = 'debit' | 'credit';

export type MovementKind = 'in' | 'out';

export type SalesOrderStatus = 'draft' | 'confirmed' | 'fulfilled' | 'cancelled';

export type PurchaseOrderStatus = 'draft' | 'ordered' | 'received' | 'cancelled';

export interface Entity {
    code: string | null;
    tax_number: string | null;
    payment_days: number | null;
    shipping_address: string | null;
    id: number;
    name: string;
    kind: string;
    phone: string | null;
    email: string | null;
    address: string | null;
    notes: string | null;
    created_at: string;
    updated_at: string;
}

export interface InventoryItem {
    tracking: 'plain' | 'batch' | 'serial';
    barcode: string | null;
    category: string | null;
    pack_unit: string | null;
    pack_size: number;
    id: number;
    name: string;
    sku: string | null;
    unit: string;
    quantity: number;
    unit_cost: string;
    reorder_level: number;
    notes: string | null;
    created_at: string;
    updated_at: string;
}

export interface InventoryMovement {
    tag: string | null;
    warehouse_id: number;
    actor_id: number | null;
    unit_cost: string | null;
    document_id: number | null;
    line_id: number | null;
    source: string | null;
    id: number;
    inventory_item_id: number;
    kind: string;
    quantity: number;
    note: string | null;
    created_at: string;
    updated_at: string;
}

export interface Account {
    id: number;
    code: string;
    name: string;
    name_en: string | null;
    kind: string;
    parent_id: number | null;
    is_group: boolean;
    created_at: string;
    updated_at: string;
}

export interface AccountWithBalance extends Account {
    balance: string;
}

export interface AccountEntry {
    revision: number;
    id: number;
    status: 'draft' | 'posted';
    reference: string | null;
    cost_center: string | null;
    attachment: string | null;
    total: string;
    description: string;
    entry_date: string;
    created_at: string;
    updated_at: string;
}

export interface AccountingSummary {
    total_debit: string;
    total_credit: string;
    balance: string;
    accounts: number;
    entries: number;
}

export interface Employee {
    id: number;
    name: string;
    job_title: string;
    department: string;
    email: string | null;
    phone: string | null;
    salary: string;
    hire_date: string;
    created_at: string;
    updated_at: string;
}

export interface SalesOrder {
    id: number;
    entity_id: number;
    order_number: string;
    status: SalesOrderStatus;
    order_date: string;
    notes: string | null;
    entity?: Entity;
    created_at: string;
    updated_at: string;
}

export interface SalesOrderSummary extends SalesOrder {
    can_delete: boolean;
    items_count: number;
    total_quantity: number;
    total: string;
}

export interface SalesOrderItem {
    delivered: number;
    warehouse_id: number;
    tag: string | null;
    id: number;
    sales_order_id: number;
    inventory_item_id: number;
    quantity: number;
    unit_price: string;
    inventory_item?: Pick<InventoryItem, 'id' | 'name' | 'sku'>;
}

export interface PurchaseOrder {
    id: number;
    entity_id: number;
    order_number: string;
    status: PurchaseOrderStatus;
    order_date: string;
    notes: string | null;
    entity?: Entity;
    created_at: string;
    updated_at: string;
}

export interface PurchaseOrderSummary extends PurchaseOrder {
    items_count: number;
    total_quantity: number;
    total: string;
}

export interface PurchaseOrderItem {
    delivered: number;
    warehouse_id: number;
    tag: string | null;
    expenses: string;
    id: number;
    purchase_order_id: number;
    inventory_item_id: number;
    quantity: number;
    unit_cost: string;
    inventory_item?: InventoryItem;
    created_at: string;
    updated_at: string;
}

export interface ReportTotals {
    sales_revenue: string;
    fulfilled_sales: number;
    open_sales: string;
    open_sales_orders: number;
    purchases_total: string;
    received_purchases: number;
    open_purchases: string;
    open_purchase_orders: number;
    inventory_value?: string;
    inventory_items: number;
    inventory_quantity: number;
    low_stock: number;
    out_of_stock: number;
    accounts: number;
    entries: number;
    total_debit: string;
    total_credit: string;
    net_balance: string;
    employees: number;
    payroll?: string;
    departments: number;
}

export interface StatusSummary {
    status: string;
    orders: number;
    total: string;
}

export interface InventoryValuation extends InventoryItem {
    value: string;
    stock_status: string;
}

export interface PayrollByDepartment {
    department: string;
    employees: number;
    total_salary: string;
}

export interface EntityTotal {
    entity_id: number;
    entity_name: string;
    orders: number;
    total: string;
}

export interface DashboardStats {
    pos_shifts: number;
    opportunities: number;
    fixed_assets: number;
    projects: number;
    production_orders: number;
    exchange_rates: number;

    entities: number;
    inventory_items: number;
    accounts: number;
    employees: number;
    sales_orders: number;
    purchase_orders: number;
    entries: number;
}
